use crate::{COMMS, NUM_COMMS};

/// Adaptive price belief used by buyers and sellers in double auctions.
#[derive(Clone, Copy, Debug)]
pub struct PriceBelief {
    pub est: f64,
}

impl PriceBelief {
    pub fn default_array(scale: f64) -> [PriceBelief; NUM_COMMS] {
        let mut arr = [PriceBelief { est: 10.0 }; NUM_COMMS];
        for i in 0..NUM_COMMS {
            arr[i].est = COMMS[i].init_price_eur * scale;
        }
        arr
    }

    pub fn adapt_buyer(&mut self, clearing_p: f64, fill_ratio: f64, floor: f64, ceil: f64) {
        if fill_ratio < 0.85 {
            self.est *= 1.045;
        } else if clearing_p < self.est * 0.92 {
            self.est = 0.72 * self.est + 0.28 * clearing_p;
        } else {
            self.est = 0.90 * self.est + 0.10 * clearing_p;
        }
        self.est = self.est.clamp(floor, ceil);
    }

    pub fn adapt_seller(&mut self, clearing_p: f64, fill_ratio: f64, floor: f64, ceil: f64) {
        if fill_ratio < 0.75 {
            self.est *= 0.955;
        } else if fill_ratio < 0.94 {
            self.est *= 0.980;
        } else if clearing_p > self.est * 1.05 {
            self.est = 0.70 * self.est + 0.30 * clearing_p;
        } else {
            self.est = 0.90 * self.est + 0.10 * clearing_p;
        }
        self.est = self.est.clamp(floor, ceil);
    }
}

/// Identifies which agent submitted an order to a market or FX book.
#[derive(Clone, Copy, Debug)]
pub enum AgentRef {
    Producer(usize),
    Pop(usize),
    Trader(usize),
    Developer(usize),
    CentralBank(usize),
}

/// Single bid or ask order in a uniform double auction.
#[derive(Clone, Copy, Debug)]
pub struct Order {
    pub agent: AgentRef,
    pub price: f64,
    pub qty: f64,
    pub tax_rate: f64,
}

/// Regional market area hosting order books for all commodities.
#[derive(Clone, Debug)]
pub struct MarketArea {
    pub id: usize,
    pub name: &'static str,
    pub country_id: usize,
    pub currency_id: usize,
    pub clearing_price: [f64; NUM_COMMS],
    pub last_vol: [f64; NUM_COMMS],
    pub bids: [Vec<Order>; NUM_COMMS],
    pub asks: [Vec<Order>; NUM_COMMS],
    pub has_ore: bool,
    pub has_arable: bool,
}

impl MarketArea {
    pub fn clear_books(&mut self) {
        for c in 0..NUM_COMMS {
            self.bids[c].clear();
            self.asks[c].clear();
        }
    }
}

/// EUR/CHF FX order book.
#[derive(Clone, Debug)]
pub struct FxMarket {
    pub rate: f64, // CHF per 1 EUR (EUR/CHF)
    pub bids: Vec<Order>,
    pub asks: Vec<Order>,
}

/// Commercial bank building merged into the market layer.
/// Holds household deposits, extends loans, and enforces Basel CAR constraints.
#[derive(Clone, Debug)]
pub struct Bank {
    pub id: usize,
    pub market_id: usize,
    pub currency_id: usize,
    pub name: &'static str,
    pub deposits: f64,
    pub loans: f64,
    pub equity: f64,
    pub lending_rate: f64,
    pub deposit_rate: f64,
    pub npl_cum: f64,
    pub credit_frozen: bool,
}

impl Bank {
    /// Capital Adequacy Ratio (equity / loans). Returns 0.0 if insolvent, else 1.0 when there are no active loans.
    pub fn car(&self) -> f64 {
        if self.equity <= 0.0 {
            0.0
        } else if self.loans > 1.0 {
            self.equity / self.loans
        } else {
            1.0
        }
    }

    /// Recomputes lending/deposit rates and freeze status from the central bank policy rate.
    pub fn update_rates(&mut self, policy_rate: f64) {
        let car = self.car();
        self.credit_frozen = car < 0.06;
        let spread = if car < 0.10 { 3.55 } else { 1.95 };
        self.lending_rate = (policy_rate + spread).clamp(0.5, 18.0);
        self.deposit_rate = (policy_rate * 0.5).clamp(0.05, 6.0);
    }

    /// Maximum new loan capacity allowed under an 8% minimum Basel CAR requirement.
    pub fn car_lending_capacity(&self) -> f64 {
        if self.credit_frozen {
            0.0
        } else {
            (self.equity.max(0.0) / 0.08 - self.loans).max(0.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curr;

    #[test]
    fn price_belief_adapts_for_buyers_and_sellers() {
        let mut buyer = PriceBelief { est: 10.0 };
        buyer.adapt_buyer(10.0, 0.5, 2.5, 100.0);
        assert!(buyer.est > 10.0);

        let mut seller = PriceBelief { est: 10.0 };
        seller.adapt_seller(10.0, 0.5, 2.5, 100.0);
        assert!(seller.est < 10.0);
    }

    #[test]
    fn bank_car_and_credit_freeze_thresholds() {
        let mut b = Bank {
            id: 0,
            market_id: 0,
            currency_id: curr::EUR,
            name: "Test Bank",
            deposits: 0.0,
            loans: 1000.0,
            equity: 120.0,
            lending_rate: 2.2,
            deposit_rate: 0.2,
            npl_cum: 0.0,
            credit_frozen: false,
        };
        b.update_rates(0.25);
        assert!(!b.credit_frozen);
        assert!((b.lending_rate - 2.20).abs() < 1e-9);
        assert!(b.car_lending_capacity() > 400.0);

        // Drop equity below 6% CAR -> bank freezes credit and widens spread
        b.equity = 50.0;
        b.update_rates(0.25);
        assert!(b.credit_frozen);
        assert_eq!(b.car_lending_capacity(), 0.0);
        assert!(b.lending_rate > 3.5);
    }

    #[test]
    fn insolvent_bank_with_no_loans_is_frozen() {
        let mut b = Bank {
            id: 0, market_id: 0, currency_id: curr::EUR, name: "Insolvent", deposits: 0.0,
            loans: 0.0, equity: -100.0, lending_rate: 2.0, deposit_rate: 0.1, npl_cum: 0.0, credit_frozen: false,
        };
        b.update_rates(0.25);
        assert!(b.credit_frozen);
        assert_eq!(b.car_lending_capacity(), 0.0);
    }
}
