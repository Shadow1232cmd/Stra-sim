use crate::market::PriceBelief;
use crate::NUM_COMMS;

#[derive(Clone, Debug)]
pub struct Pop {
    pub id: usize,
    pub market_id: usize,
    pub currency_id: usize,
    pub labor_comm: usize,
    pub size: f64,             // Total population (workers + dependents)
    pub workforce_ratio: f64,  // Fraction actively participating in the labor force (0.0..1.0)
    pub cash: f64,             // Local currency
    pub deposits: f64,         // Local Bank deposits (included in M1)
    pub beliefs: [PriceBelief; NUM_COMMS],
    pub last_wage: f64,
    pub last_emp: f64,
    pub unemp_rate: f64,       // Share of labor force currently unemployed
    pub sol: f64,
    pub food_eaten: f64,
    pub goods_used: f64,
    pub housing_used: f64,
}

impl Pop {
    /// Active labor force participating in the labor double auction.
    pub fn labor_force(&self) -> f64 {
        (self.size * self.workforce_ratio).max(0.0)
    }

    /// Non-working dependents (children, retirees, students) who still consume & need housing.
    pub fn dependents(&self) -> f64 {
        (self.size - self.labor_force()).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{comm, curr};

    #[test]
    fn workforce_and_dependents_sum_to_total_size() {
        let p = Pop {
            id: 0,
            market_id: 0,
            currency_id: curr::EUR,
            labor_comm: comm::MANUAL_LABOR,
            size: 100.0,
            workforce_ratio: 0.78,
            cash: 1000.0,
            deposits: 0.0,
            beliefs: PriceBelief::default_array(1.0),
            last_wage: 12.0,
            last_emp: 70.0,
            unemp_rate: 0.10,
            sol: 10.0,
            food_eaten: 0.0,
            goods_used: 0.0,
            housing_used: 0.0,
        };
        assert!((p.labor_force() - 78.0).abs() < 1e-9);
        assert!((p.dependents() - 22.0).abs() < 1e-9);
        assert!((p.labor_force() + p.dependents() - p.size).abs() < 1e-9);
    }
}
