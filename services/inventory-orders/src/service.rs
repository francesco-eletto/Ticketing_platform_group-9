use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::domain::{Email, HoldRecord, HoldState, SeatId, SeatStatus};

#[derive(Debug, PartialEq, Eq)]
pub enum StoreError {
    Failed(String),
    Duplicate,
}

/// Repository port for holds and local seat inventory.
#[async_trait]
pub trait HoldRepository: Send + Sync {
    async fn begin(&self) -> Result<Box<dyn HoldTransaction>, StoreError>;
    async fn find(&self, hold_id: i64) -> Result<Option<HoldRecord>, StoreError>;
    async fn active(&self) -> Result<Vec<HoldRecord>, StoreError>;
    async fn seat_status(&self, event_id: i64, label: &str) -> Result<Option<SeatStatus>, StoreError>;
}

#[async_trait]
pub trait HoldTransaction: Send {
    async fn change_seat_status(
        &mut self,
        event_id: i64,
        label: &str,
        from: SeatStatus,
        to: SeatStatus,
    ) -> Result<bool, StoreError>;
    async fn next_id(&mut self) -> Result<i64, StoreError>;
    async fn save(&mut self, hold: &HoldRecord) -> Result<(), StoreError>;
    async fn commit(self: Box<Self>) -> Result<(), StoreError>;
    async fn lock_customer(&mut self, customer: &str) -> Result<(), StoreError>;
    async fn count_active_for(&mut self, customer: &str) -> Result<usize, StoreError>;
}

pub trait Clock: Send + Sync {
    fn now(&self) -> DateTime<Utc>;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum HoldError {
    UnknownSeat,
    SeatNotFree,
    TooManyHolds(usize),
    Store(StoreError),
}

impl From<StoreError> for HoldError {
    fn from(e: StoreError) -> HoldError {
        HoldError::Store(e)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReleaseError {
    UnknownHold,
    Refused(HoldState),
    Store(StoreError),
}

impl From<StoreError> for ReleaseError {
    fn from(e: StoreError) -> ReleaseError {
        ReleaseError::Store(e)
    }
}

pub struct HoldService {
    holds: Arc<dyn HoldRepository>,
    clock: Arc<dyn Clock>,
    hold_ttl_seconds: i64,
    max_holds_per_customer: usize,
}

impl HoldService {
    pub fn new(
        holds: Arc<dyn HoldRepository>,
        clock: Arc<dyn Clock>,
        hold_ttl_seconds: i64,
        max_holds_per_customer: usize,
    ) -> HoldService {
        HoldService {
            holds,
            clock,
            hold_ttl_seconds,
            max_holds_per_customer,
        }
    }

    pub async fn place_hold(
        &self,
        event_id: i64,
        seat: &SeatId,
        customer: Option<&Email>,
    ) -> Result<HoldRecord, HoldError> {
        let seat = seat.as_str();
        if self.holds.seat_status(event_id, seat).await?.is_none() {
            return Err(HoldError::UnknownSeat);
        }

        let mut tx = self.holds.begin().await?;

        if let Some(customer) = customer {
            tx.lock_customer(customer.as_str()).await?;
            if tx.count_active_for(customer.as_str()).await? >= self.max_holds_per_customer {
                return Err(HoldError::TooManyHolds(self.max_holds_per_customer));
            }
        }

        if !tx.change_seat_status(event_id, seat, SeatStatus::Free, SeatStatus::Held).await? {
            return Err(HoldError::SeatNotFree);
        }

        let expires_at = self.clock.now() + chrono::Duration::seconds(self.hold_ttl_seconds);
        let hold = HoldRecord {
            hold_id: tx.next_id().await?,
            event_id,
            seat: seat.to_string(),
            expires_at,
            state: HoldState::Active,
            customer: customer.map(|c| c.as_str().to_string()),
        };
        tx.save(&hold).await.map_err(|e| match e {
            StoreError::Duplicate => HoldError::SeatNotFree,
            other => HoldError::Store(other),
        })?;
        tx.commit().await?;
        Ok(hold)
    }

    pub async fn hold(&self, hold_id: i64) -> Result<Option<HoldRecord>, StoreError> {
        self.holds.find(hold_id).await
    }

    pub async fn release_hold(&self, hold_id: i64) -> Result<HoldRecord, ReleaseError> {
        let hold = self.holds.find(hold_id).await?.ok_or(ReleaseError::UnknownHold)?;
        let state = hold.state.release().map_err(|refused| ReleaseError::Refused(refused.from))?;
        if state == hold.state {
            return Ok(hold);
        }
        let released = HoldRecord { state, ..hold };
        let mut tx = self.holds.begin().await?;
        tx.save(&released).await?;
        tx.change_seat_status(released.event_id, &released.seat, SeatStatus::Held, SeatStatus::Free).await?;
        tx.commit().await?;
        Ok(released)
    }

    pub async fn expire_due(&self) -> Result<usize, StoreError> {
        let now = self.clock.now();
        let due: Vec<HoldRecord> =
            self.holds.active().await?.into_iter().filter(|h| h.expires_at <= now).collect();
        if due.is_empty() {
            return Ok(0);
        }
        let mut tx = self.holds.begin().await?;
        for hold in &due {
            let Ok(state) = hold.state.expire() else { continue };
            tx.save(&HoldRecord { state, ..hold.clone() }).await?;
            tx.change_seat_status(hold.event_id, &hold.seat, SeatStatus::Held, SeatStatus::Free).await?;
        }
        tx.commit().await?;
        Ok(due.len())
    }
}