use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::migrate::{MigrateError, Migrator};
use sqlx::postgres::PgDatabaseError;
use sqlx::{FromRow, PgPool, Postgres, Transaction};

use crate::domain::{HoldRecord, HoldState, SeatStatus};
use crate::service::{HoldRepository, HoldTransaction, StoreError};

pub fn migrator() -> Migrator {
    let mut migrator = sqlx::migrate!();
    migrator.set_ignore_missing(true);
    migrator
}

pub fn migration_failure(e: &MigrateError) -> String {
    let MigrateError::ExecuteMigration(sqlx::Error::Database(db), version) = e else {
        return e.to_string();
    };
    let detail = db.try_downcast_ref::<PgDatabaseError>().and_then(|pg| pg.detail()).unwrap_or("");
    format!("migration {version}: {}\n{detail}", db.message())
}

pub async fn schema_version(pool: &PgPool) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT coalesce(max(version), 0) FROM _sqlx_migrations WHERE success")
        .fetch_one(pool)
        .await
}

impl From<sqlx::Error> for StoreError {
    fn from(e: sqlx::Error) -> StoreError {
        match e {
            sqlx::Error::Database(db) if db.is_unique_violation() => StoreError::Duplicate,
            other => StoreError::Failed(other.to_string()),
        }
    }
}

fn status_of(text: &str) -> SeatStatus {
    match text {
        "FREE" => SeatStatus::Free,
        "HELD" => SeatStatus::Held,
        _ => SeatStatus::Sold,
    }
}

fn text_of(status: SeatStatus) -> &'static str {
    match status {
        SeatStatus::Free => "FREE",
        SeatStatus::Held => "HELD",
        SeatStatus::Sold => "SOLD",
    }
}

#[derive(FromRow)]
struct HoldRow {
    id: i64,
    event_id: i64,
    seat: String,
    state: String,
    expires_at: DateTime<Utc>,
    customer_email: Option<String>,
}

impl From<HoldRow> for HoldRecord {
    fn from(r: HoldRow) -> HoldRecord {
        HoldRecord {
            hold_id: r.id,
            event_id: r.event_id,
            seat: r.seat,
            expires_at: r.expires_at,
            state: hold_state_of(&r.state),
            customer: r.customer_email,
        }
    }
}

pub struct PgHolds {
    pool: PgPool,
}

impl PgHolds {
    pub fn new(pool: PgPool) -> PgHolds {
        PgHolds { pool }
    }
}

fn hold_state_of(text: &str) -> HoldState {
    match text {
        "ACTIVE" => HoldState::Active,
        "RELEASED" => HoldState::Released,
        "EXPIRED" => HoldState::Expired,
        _ => HoldState::Converted,
    }
}

fn hold_state_text(state: HoldState) -> &'static str {
    match state {
        HoldState::Active => "ACTIVE",
        HoldState::Released => "RELEASED",
        HoldState::Expired => "EXPIRED",
        HoldState::Converted => "CONVERTED",
    }
}

#[async_trait]
impl HoldRepository for PgHolds {
    async fn begin(&self) -> Result<Box<dyn HoldTransaction>, StoreError> {
        Ok(Box::new(PgTransaction { tx: self.pool.begin().await? }))
    }

    async fn find(&self, hold_id: i64) -> Result<Option<HoldRecord>, StoreError> {
        let row = sqlx::query_as::<_, HoldRow>(
            "SELECT id, event_id, seat, state, expires_at, customer_email FROM holds WHERE id = $1",
        )
        .bind(hold_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(HoldRecord::from))
    }

    async fn active(&self) -> Result<Vec<HoldRecord>, StoreError> {
        let rows = sqlx::query_as::<_, HoldRow>(
            "SELECT id, event_id, seat, state, expires_at, customer_email FROM holds WHERE state = 'ACTIVE'",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(HoldRecord::from).collect())
    }

    async fn seat_status(&self, event_id: i64, label: &str) -> Result<Option<SeatStatus>, StoreError> {
        let status: Option<String> =
            sqlx::query_scalar("SELECT status FROM seats WHERE event_id = $1 AND label = $2")
                .bind(event_id)
                .bind(label)
                .fetch_optional(&self.pool)
                .await?;
        Ok(status.as_deref().map(status_of))
    }
}

pub struct PgTransaction {
    tx: Transaction<'static, Postgres>,
}

#[async_trait]
impl HoldTransaction for PgTransaction {
    async fn change_seat_status(
        &mut self,
        event_id: i64,
        label: &str,
        from: SeatStatus,
        to: SeatStatus,
    ) -> Result<bool, StoreError> {
        let res = sqlx::query(
            "UPDATE seats SET status = $1, version = version + 1 \
             WHERE event_id = $2 AND label = $3 AND status = $4",
        )
        .bind(text_of(to))
        .bind(event_id)
        .bind(label)
        .bind(text_of(from))
        .execute(&mut *self.tx)
        .await?;
        Ok(res.rows_affected() == 1)
    }

    async fn next_id(&mut self) -> Result<i64, StoreError> {
        let id: i64 = sqlx::query_scalar("SELECT nextval('hold_ids')")
            .fetch_one(&mut *self.tx)
            .await?;
        Ok(id)
    }

    async fn save(&mut self, hold: &HoldRecord) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO holds (id, event_id, seat, state, expires_at, customer_email) \
             VALUES ($1, $2, $3, $4, $5, $6) \
             ON CONFLICT (id) DO UPDATE SET state = EXCLUDED.state",
        )
        .bind(hold.hold_id)
        .bind(hold.event_id)
        .bind(&hold.seat)
        .bind(hold_state_text(hold.state))
        .bind(hold.expires_at)
        .bind(&hold.customer)
        .execute(&mut *self.tx)
        .await?;
        Ok(())
    }

    async fn commit(self: Box<Self>) -> Result<(), StoreError> {
        Ok(self.tx.commit().await?)
    }

    async fn lock_customer(&mut self, customer: &str) -> Result<(), StoreError> {
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
            .bind(customer)
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    async fn count_active_for(&mut self, customer: &str) -> Result<usize, StoreError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM holds WHERE customer_email = $1 AND state = 'ACTIVE'",
        )
        .bind(customer)
        .fetch_one(&mut *self.tx)
        .await?;
        Ok(count as usize)
    }
}