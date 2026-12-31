use crate::market::{AgentRef, Bank, FxMarket, MarketArea, Order, PriceBelief};
use crate::pop::Pop;
use crate::{comm, curr, COMMS, NUM_COMMS, NUM_CURRS, RECIPES};

#[derive(Clone, Debug)]
pub struct Country {
    pub id: usize,
    pub name: &'static str,
    pub currency_id: usize,
    pub tax_rate: f64,
    pub min_wage: f64,
    pub tariff_rate: f64,
    pub treasury: f64,
}

#[derive(Clone, Debug)]
pub struct Producer {
    pub id: usize,
    pub market_id: usize,
    pub currency_id: usize,
    pub recipe_id: usize,
    pub capacity: f64,
    pub tfp: f64,
    pub cash: f64,
    pub debt: f64,
    pub inv: [f64; NUM_COMMS],
    pub beliefs: [PriceBelief; NUM_COMMS],
    pub last_runs: f64,
    pub last_profit: f64,
    pub distress_weeks: u32,
    pub bankrupt: bool,
    pub is_greenfield: bool,
    pub was_automated: bool,
}

#[derive(Clone, Debug)]
pub struct Trader {
    pub id: usize,
    pub market_a: usize,
    pub market_b: usize,
    pub cash_eur: f64,
    pub cash_chf: f64,
    pub inv_a: [f64; 4],
    pub inv_b: [f64; 4],
    pub net_flow_ab: [f64; 4],
    pub tariff_ab: f64,
    pub freight_eur: f64,
}

#[derive(Clone, Debug)]
pub struct Developer {
    pub id: usize,
    pub market_id: usize,
    pub currency_id: usize,
    pub housing_stock: f64,
    pub land_cap: f64,
    pub avail_rent: f64,
    pub house_price: f64,
    pub steel_per_unit: f64,
    pub labor_per_unit: f64,
    pub inv_steel: f64,
    pub inv_labor: f64,
    pub pipeline: [f64; 4],
    pub target_build: f64,
    pub units_built: f64,
    pub cash: f64,
    pub debt: f64,
    pub distress_weeks: u32,
    pub bankrupt: bool,
    pub beliefs: [PriceBelief; NUM_COMMS],
}

#[derive(Clone, Debug)]
pub struct CentralBank {
    pub currency_id: usize,
    pub name: &'static str,
    pub policy_rate: f64,
    pub peg_active: bool,
    pub peg_target: f64, // EUR/CHF (e.g. 1.20)
    pub eur_reserves: f64,
    pub chf_reserves: f64,
}

#[derive(Clone, Debug)]
pub struct World {
    pub tick: u64,
    pub countries: Vec<Country>,
    pub markets: Vec<MarketArea>,
    pub producers: Vec<Producer>,
    pub pops: Vec<Pop>,
    pub traders: Vec<Trader>,
    pub developers: Vec<Developer>,
    pub banks: Vec<Bank>,
    pub cbs: Vec<CentralBank>,
    pub fx: FxMarket,
    pub init_m1: [f64; NUM_CURRS],
    pub cum_credit: [f64; NUM_CURRS],
    pub max_res: [f64; NUM_CURRS],
    pub greenfields_spawned: u32,
    pub automations_triggered: u32,
    pub bankruptcies: u32,
}

impl World {
    pub fn total_m1(&self, cur: usize) -> f64 {
        let mut s = 0.0;
        for c in &self.countries {
            if c.currency_id == cur {
                s += c.treasury;
            }
        }
        for p in &self.producers {
            if p.currency_id == cur {
                s += p.cash;
            }
        }
        for h in &self.pops {
            if h.currency_id == cur {
                s += h.cash + h.deposits;
            }
        }
        for d in &self.developers {
            if d.currency_id == cur {
                s += d.cash;
            }
        }
        for b in &self.banks {
            if b.currency_id == cur {
                s += b.equity;
            }
        }
        for t in &self.traders {
            s += if cur == curr::EUR { t.cash_eur } else { t.cash_chf };
        }
        for cb in &self.cbs {
            s += if cur == curr::EUR { cb.eur_reserves } else { cb.chf_reserves };
        }
        s
    }

    fn agent_cash_mut(&mut self, a: AgentRef, cur: usize) -> &mut f64 {
        match a {
            AgentRef::Producer(i) => &mut self.producers[i].cash,
            AgentRef::Pop(i) => &mut self.pops[i].cash,
            AgentRef::Developer(i) => &mut self.developers[i].cash,
            AgentRef::Trader(i) => {
                if cur == curr::EUR {
                    &mut self.traders[i].cash_eur
                } else {
                    &mut self.traders[i].cash_chf
                }
            }
            AgentRef::CentralBank(i) => {
                if cur == curr::EUR {
                    &mut self.cbs[i].eur_reserves
                } else {
                    &mut self.cbs[i].chf_reserves
                }
            }
        }
    }

    fn agent_inv_add(&mut self, a: AgentRef, mid: usize, c: usize, delta: f64) {
        match a {
            AgentRef::Producer(i) => self.producers[i].inv[c] += delta,
            AgentRef::Developer(i) => {
                if c == comm::HOUSING {
                    self.developers[i].avail_rent += delta;
                } else if c == comm::STEEL {
                    self.developers[i].inv_steel += delta;
                } else if c == comm::MANUAL_LABOR {
                    self.developers[i].inv_labor += delta;
                }
            }
            AgentRef::Pop(i) => {
                if delta > 0.0 {
                    if c == comm::FOOD {
                        self.pops[i].food_eaten += delta;
                    } else if c == comm::GOODS {
                        self.pops[i].goods_used += delta;
                    } else if c == comm::HOUSING {
                        self.pops[i].housing_used += delta;
                    }
                } else if c == self.pops[i].labor_comm {
                    self.pops[i].last_emp += -delta;
                }
            }
            AgentRef::Trader(i) => {
                if c < 4 {
                    if self.traders[i].market_a == mid {
                        self.traders[i].inv_a[c] += delta;
                    } else {
                        self.traders[i].inv_b[c] += delta;
                    }
                }
            }
            AgentRef::CentralBank(_) => {}
        }
    }

    fn agent_belief_adapt(&mut self, a: AgentRef, c: usize, p: f64, is_buyer: bool, fill: f64, floor: f64, ceil: f64) {
        match a {
            AgentRef::Producer(i) => {
                if is_buyer {
                    self.producers[i].beliefs[c].adapt_buyer(p, fill, floor, ceil);
                } else {
                    self.producers[i].beliefs[c].adapt_seller(p, fill, floor, ceil);
                }
            }
            AgentRef::Pop(i) => {
                if is_buyer {
                    self.pops[i].beliefs[c].adapt_buyer(p, fill, floor, ceil);
                } else {
                    self.pops[i].beliefs[c].adapt_seller(p, fill, floor, ceil);
                    self.pops[i].last_wage = p;
                }
            }
            AgentRef::Developer(i) => {
                if is_buyer {
                    self.developers[i].beliefs[c].adapt_buyer(p, fill, floor, ceil);
                } else {
                    self.developers[i].beliefs[c].adapt_seller(p, fill, floor, ceil);
                }
            }
            AgentRef::Trader(_) | AgentRef::CentralBank(_) => {}
        }
    }

    fn clear_auction(&mut self, mid: usize, c: usize) {
        let cur = self.markets[mid].currency_id;
        let cid = self.markets[mid].country_id;
        let scale = if cur == curr::CHF { self.fx.rate } else { 1.0 };
        let floor = if c == comm::MANUAL_LABOR || c == comm::SKILLED_LABOR {
            self.countries[cid].min_wage
        } else {
            COMMS[c].init_price_eur * 0.25 * scale
        };
        let ceil = COMMS[c].init_price_eur * 10.0 * scale;

        let mut bids = std::mem::take(&mut self.markets[mid].bids[c]);
        let mut asks = std::mem::take(&mut self.markets[mid].asks[c]);

        bids.sort_by(|a, b| b.price.partial_cmp(&a.price).unwrap_or(std::cmp::Ordering::Equal));
        asks.sort_by(|a, b| a.price.partial_cmp(&b.price).unwrap_or(std::cmp::Ordering::Equal));

        let mut bid_filled = vec![0.0_f64; bids.len()];
        let mut ask_filled = vec![0.0_f64; asks.len()];

        let mut i = 0;
        let mut j = 0;
        let mut total_vol = 0.0_f64;
        let mut last_p = self.markets[mid].clearing_price[c];

        while i < bids.len() && j < asks.len() && bids[i].price >= asks[j].price {
            let p = 0.5 * (bids[i].price + asks[j].price);
            let b_rem = bids[i].qty - bid_filled[i];
            let a_rem = asks[j].qty - ask_filled[j];
            let b_cash = *self.agent_cash_mut(bids[i].agent, cur);
            let max_afford = if p > 1e-9 { (b_cash / p).max(0.0) } else { 0.0 };
            let q = b_rem.min(a_rem).min(max_afford);

            if q > 1e-7 {
                let gross = p * q;
                let tax = gross * asks[j].tax_rate;
                *self.agent_cash_mut(bids[i].agent, cur) -= gross;
                *self.agent_cash_mut(asks[j].agent, cur) += gross - tax;
                self.countries[cid].treasury += tax;

                self.agent_inv_add(bids[i].agent, mid, c, q);
                self.agent_inv_add(asks[j].agent, mid, c, -q);

                bid_filled[i] += q;
                ask_filled[j] += q;
                total_vol += q;
                last_p = p;
            }

            if bids[i].qty - bid_filled[i] <= 1e-7 || max_afford <= 1e-7 {
                i += 1;
            }
            if asks[j].qty - ask_filled[j] <= 1e-7 {
                j += 1;
            }
        }

        if total_vol > 1e-6 {
            self.markets[mid].clearing_price[c] = last_p.clamp(floor, ceil);
        } else if !bids.is_empty() && asks.is_empty() {
            self.markets[mid].clearing_price[c] = (self.markets[mid].clearing_price[c] * 1.04).clamp(floor, ceil);
        } else if bids.is_empty() && !asks.is_empty() {
            self.markets[mid].clearing_price[c] = (self.markets[mid].clearing_price[c] * 0.96).clamp(floor, ceil);
        }
        self.markets[mid].last_vol[c] = total_vol;

        let cp = self.markets[mid].clearing_price[c];
        for (idx, b) in bids.iter().enumerate() {
            let fill = if b.qty > 1e-9 { bid_filled[idx] / b.qty } else { 1.0 };
            self.agent_belief_adapt(b.agent, c, cp, true, fill, floor, ceil);
        }
        for (idx, a) in asks.iter().enumerate() {
            let fill = if a.qty > 1e-9 { ask_filled[idx] / a.qty } else { 1.0 };
            self.agent_belief_adapt(a.agent, c, cp, false, fill, floor, ceil);
        }
    }

    fn clear_fx_auction(&mut self) {
        let mut bids = std::mem::take(&mut self.fx.bids);
        let mut asks = std::mem::take(&mut self.fx.asks);

        bids.sort_by(|a, b| b.price.partial_cmp(&a.price).unwrap_or(std::cmp::Ordering::Equal));
        asks.sort_by(|a, b| a.price.partial_cmp(&b.price).unwrap_or(std::cmp::Ordering::Equal));

        let mut i = 0;
        let mut j = 0;
        let mut total_eur = 0.0_f64;
        let mut last_rate = self.fx.rate;

        while i < bids.len() && j < asks.len() && bids[i].price >= asks[j].price {
            let rate = match (bids[i].agent, asks[j].agent) {
                (AgentRef::CentralBank(_), _) => bids[i].price,
                (_, AgentRef::CentralBank(_)) => asks[j].price,
                _ => 0.5 * (bids[i].price + asks[j].price),
            };
            let b_chf = *self.agent_cash_mut(bids[i].agent, curr::CHF);
            let s_eur = *self.agent_cash_mut(asks[j].agent, curr::EUR);
            let max_b_eur = if rate > 1e-6 { (b_chf / rate).max(0.0) } else { 0.0 };
            let q_eur = bids[i].qty.min(asks[j].qty).min(max_b_eur).min(s_eur);

            if q_eur > 1e-6 {
                let chf_amt = q_eur * rate;
                *self.agent_cash_mut(bids[i].agent, curr::CHF) -= chf_amt;
                *self.agent_cash_mut(bids[i].agent, curr::EUR) += q_eur;
                *self.agent_cash_mut(asks[j].agent, curr::EUR) -= q_eur;
                *self.agent_cash_mut(asks[j].agent, curr::CHF) += chf_amt;

                bids[i].qty -= q_eur;
                asks[j].qty -= q_eur;
                total_eur += q_eur;
                last_rate = rate;
            }

            if bids[i].qty <= 1e-6 || max_b_eur <= 1e-6 {
                i += 1;
            }
            if asks[j].qty <= 1e-6 || s_eur <= 1e-6 {
                j += 1;
            }
        }

        if total_eur > 1e-5 {
            self.fx.rate = last_rate.clamp(0.45, 2.50);
        } else if !bids.is_empty() && asks.is_empty() {
            let target = bids[0].price.clamp(0.45, 2.50);
            self.fx.rate = 0.55 * self.fx.rate + 0.45 * target;
        } else if bids.is_empty() && !asks.is_empty() {
            let target = asks[0].price.clamp(0.45, 2.50);
            self.fx.rate = 0.55 * self.fx.rate + 0.45 * target;
        }
    }

    pub fn step_tick(&mut self) {
        self.tick += 1;
        for m in &mut self.markets {
            m.clear_books();
        }
        self.fx.bids.clear();
        self.fx.asks.clear();

        let mut net_credit = [0.0_f64; NUM_CURRS];

        // Phase 0: Banks, credit servicing, deposits
        for b in &mut self.banks {
            let pol = self.cbs[b.currency_id].policy_rate;
            b.update_rates(pol);
        }

        for h in &mut self.pops {
            let mid = h.market_id;
            let b = &mut self.banks[mid];
            let target_cash = h.size * h.last_wage.max(12.0) * 3.5;
            if h.cash > target_cash * 1.6 {
                let dep = (h.cash - target_cash) * 0.15;
                h.cash -= dep;
                h.deposits += dep;
                b.deposits += dep;
            } else if h.cash < target_cash * 0.85 && h.deposits > 0.0 {
                let wd = ((target_cash - h.cash) * 0.45).min(h.deposits);
                h.deposits -= wd;
                h.cash += wd;
                b.deposits = (b.deposits - wd).max(0.0);
            }
            if h.deposits > 1.0 {
                let interest = (h.deposits * (b.deposit_rate / 100.0 / 52.0)).min(b.equity * 0.005);
                if interest > 0.0 {
                    b.equity -= interest;
                    h.cash += interest;
                }
            }
            h.last_emp = 0.0;
            h.food_eaten = 0.0;
            h.goods_used = 0.0;
            h.housing_used = 0.0;
            for c in 0..NUM_COMMS {
                let cp = self.markets[mid].clearing_price[c];
                h.beliefs[c].est = 0.90 * h.beliefs[c].est + 0.10 * cp;
            }
        }

        for p in &mut self.producers {
            if p.bankrupt {
                continue;
            }
            let mid = p.market_id;
            let cur = p.currency_id;
            let b = &mut self.banks[mid];

            for c in 0..NUM_COMMS {
                let cp = self.markets[mid].clearing_price[c];
                p.beliefs[c].est = 0.80 * p.beliefs[c].est + 0.20 * cp;
            }

            if p.debt > 1e-6 {
                let interest = p.debt * (b.lending_rate / 100.0 / 52.0);
                if p.cash >= interest {
                    p.cash -= interest;
                    b.equity += interest;
                    p.distress_weeks = 0;
                } else {
                    let unpaid = interest - p.cash.max(0.0);
                    let paid = p.cash.max(0.0);
                    p.cash -= paid;
                    b.equity += paid;
                    // Item 2: Capitalize 100% of unpaid interest to borrower debt, bank loans, equity & net_credit
                    p.debt += unpaid;
                    b.loans += unpaid;
                    b.equity += unpaid;
                    net_credit[cur] += unpaid;
                    p.distress_weeks += 1;
                }
                let repay = (p.debt * 0.015).min(p.cash.max(0.0) * 0.30);
                if repay > 1e-6 {
                    p.cash -= repay;
                    p.debt -= repay;
                    b.loans -= repay;
                    net_credit[cur] -= repay;
                }
            }

            if p.cash < 5.0 && p.debt > 10.0 {
                p.distress_weeks += 1;
            } else if p.cash > 60.0 {
                p.distress_weeks = 0;
            }

            if p.distress_weeks >= 8 {
                let recover = p.cash.max(0.0).min(p.debt);
                p.cash -= recover;
                p.debt -= recover;
                b.loans -= recover;
                net_credit[cur] -= recover;

                let npl = p.debt;
                if npl > 0.0 {
                    b.loans -= npl;
                    b.equity -= npl;
                    b.npl_cum += npl;
                    net_credit[cur] -= npl;
                    p.debt = 0.0;
                }
                p.capacity = 0.0;
                p.bankrupt = true;
                self.bankruptcies += 1;
                continue;
            }

            let rcp = &RECIPES[p.recipe_id];
            let exp_in_cost = (rcp.in_raw * self.markets[mid].clearing_price[comm::RAW_MAT]
                + rcp.in_steel * self.markets[mid].clearing_price[comm::STEEL]
                + rcp.in_manual * self.markets[mid].clearing_price[comm::MANUAL_LABOR]
                + rcp.in_skilled * self.markets[mid].clearing_price[comm::SKILLED_LABOR])
                .max(1.0);
            let wc_need = (p.capacity * 0.85 * exp_in_cost).max(160.0);
            if p.cash < wc_need && !b.credit_frozen {
                let car_cap = b.car_lending_capacity();
                let scale = if cur == curr::CHF { self.fx.rate } else { 1.0 };
                let max_firm_debt = p.capacity * 90.0 * scale;
                let want = (wc_need - p.cash).min((max_firm_debt - p.debt).max(0.0));
                let grant = want.min(car_cap * 0.50);
                if grant > 1.0 {
                    b.loans += grant;
                    net_credit[cur] += grant;
                    p.cash += grant;
                    p.debt += grant;
                }
            }
        }

        for d in &mut self.developers {
            if d.bankrupt {
                // Receivership: no new construction, but existing homes stay on the rental market.
                d.avail_rent = d.housing_stock;
                d.target_build = 0.0;
                continue;
            }
            let mid = d.market_id;
            let cur = d.currency_id;
            let scale = if cur == curr::CHF { self.fx.rate } else { 1.0 };
            let b = &mut self.banks[mid];

            d.avail_rent = d.housing_stock;
            let done = d.pipeline[0];
            d.housing_stock = (d.housing_stock * 0.9985 + done).max(5.0);
            d.units_built += done;
            d.pipeline[0] = d.pipeline[1];
            d.pipeline[1] = d.pipeline[2];
            d.pipeline[2] = d.pipeline[3];
            d.pipeline[3] = 0.0;

            for c in 0..NUM_COMMS {
                let cp = self.markets[mid].clearing_price[c];
                d.beliefs[c].est = 0.90 * d.beliefs[c].est + 0.10 * cp;
            }

            if d.debt > 1e-6 {
                let interest = d.debt * (b.lending_rate / 100.0 / 52.0);
                if d.cash >= interest {
                    d.cash -= interest;
                    b.equity += interest;
                    d.distress_weeks = 0;
                } else {
                    // Items 1 & 2: Capitalize 100% of unpaid interest to d.debt, b.loans, b.equity & net_credit
                    let unpaid = interest - d.cash.max(0.0);
                    let paid = d.cash.max(0.0);
                    d.cash -= paid;
                    b.equity += paid;
                    d.debt += unpaid;
                    b.loans += unpaid;
                    b.equity += unpaid;
                    net_credit[cur] += unpaid;
                    d.distress_weeks += 1;
                }
                let repay = (d.debt * 0.015).min(d.cash.max(0.0) * 0.25);
                if repay > 1e-6 {
                    d.cash -= repay;
                    d.debt -= repay;
                    b.loans -= repay;
                    net_credit[cur] -= repay;
                }
            }

            // Item 1: Developer default after 8 consecutive missed weeks (same as producers)
            if d.distress_weeks >= 8 {
                let recover = d.cash.max(0.0).min(d.debt);
                d.cash -= recover;
                d.debt -= recover;
                b.loans -= recover;
                net_credit[cur] -= recover;

                let npl = d.debt;
                if npl > 0.0 {
                    b.loans -= npl;
                    b.equity -= npl;
                    b.npl_cum += npl;
                    net_credit[cur] -= npl;
                    d.debt = 0.0;
                }
                d.avail_rent = 0.0;
                d.target_build = 0.0;
                d.bankrupt = true;
                self.bankruptcies += 1;
                continue;
            }

            // Realistic mortgage cap-rate valuation
            let exp_rent = d.beliefs[comm::HOUSING].est;
            let cap_rate = (0.04 + (b.lending_rate / 100.0)).max(0.045);
            d.house_price = (exp_rent * 1.45) / cap_rate;

            let occ_ratio = d.housing_stock / d.land_cap.max(1.0);
            let build_mult = 1.0 + 1.8 * occ_ratio * occ_ratio;
            d.steel_per_unit = 2.6 * build_mult;
            d.labor_per_unit = 2.0 * build_mult;

            let exp_unit_cost = d.steel_per_unit * d.beliefs[comm::STEEL].est
                + d.labor_per_unit * d.beliefs[comm::MANUAL_LABOR].est;
            let unit_margin = (d.house_price - exp_unit_cost) / exp_unit_cost.max(1.0);
            let max_build_wk = (d.housing_stock * 0.011).max(0.25);

            if unit_margin > 0.08 && (!b.credit_frozen || d.cash >= exp_unit_cost * 0.5) {
                let intensity = ((unit_margin - 0.05) * 1.6).clamp(0.10, 1.0);
                d.target_build = max_build_wk * intensity;
            } else if occ_ratio < 0.55 {
                d.target_build = max_build_wk * 0.05;
            } else {
                d.target_build = 0.0;
            }

            if d.target_build > 0.05 && unit_margin > 0.10 && !b.credit_frozen {
                let cash_need = d.target_build * exp_unit_cost * 1.4;
                if d.cash < cash_need {
                    let car_cap = b.car_lending_capacity();
                    let max_dev_debt = d.housing_stock * 80.0 * scale;
                    let want = (cash_need - d.cash).min((max_dev_debt - d.debt).max(0.0));
                    let grant = want.min(car_cap * 0.25);
                    if grant > 1.0 {
                        b.loans += grant;
                        net_credit[cur] += grant;
                        d.cash += grant;
                        d.debt += grant;
                    }
                }
            }
        }

        // Phase 1: Labor double auctions
        for i in 0..self.pops.len() {
            let h = &self.pops[i];
            let mid = h.market_id;
            let cid = self.markets[mid].country_id;
            let min_w = self.countries[cid].min_wage;
            let tax_r = self.countries[cid].tax_rate;
            let ask_p = (h.beliefs[h.labor_comm].est * 0.96).max(min_w);
            let supply = h.labor_force();
            if supply > 1e-4 {
                self.markets[mid].asks[h.labor_comm].push(Order {
                    agent: AgentRef::Pop(i),
                    price: ask_p,
                    qty: supply,
                    tax_rate: tax_r,
                });
            }
        }

        for i in 0..self.producers.len() {
            let p = &self.producers[i];
            if p.bankrupt || p.capacity <= 0.1 {
                continue;
            }
            let rcp = &RECIPES[p.recipe_id];
            let mid = p.market_id;
            let cid = self.markets[mid].country_id;
            let min_w = self.countries[cid].min_wage;

            let mat_runs = if rcp.in_raw > 0.0 && rcp.in_steel > 0.0 {
                (p.inv[comm::RAW_MAT] / rcp.in_raw).min(p.inv[comm::STEEL] / rcp.in_steel)
            } else if rcp.in_raw > 0.0 {
                p.inv[comm::RAW_MAT] / rcp.in_raw
            } else if rcp.in_steel > 0.0 {
                p.inv[comm::STEEL] / rcp.in_steel
            } else {
                p.capacity
            };
            let out_inv = p.inv[rcp.out_comm];
            let inv_cap = (p.capacity * 3.0).max(1.0);
            let throttle = (1.0 - (out_inv / inv_cap)).clamp(0.15, 1.0);
            let target_runs = (p.capacity * throttle).min(mat_runs.max(p.capacity * 0.25));
            let m_need = (target_runs * rcp.in_manual - p.inv[comm::MANUAL_LABOR]).max(0.0);
            let s_need = (target_runs * rcp.in_skilled - p.inv[comm::SKILLED_LABOR]).max(0.0);

            if m_need > 1e-4 {
                self.markets[mid].bids[comm::MANUAL_LABOR].push(Order {
                    agent: AgentRef::Producer(i),
                    price: (p.beliefs[comm::MANUAL_LABOR].est * 1.05).max(min_w),
                    qty: m_need,
                    tax_rate: 0.0,
                });
            }
            if s_need > 1e-4 {
                self.markets[mid].bids[comm::SKILLED_LABOR].push(Order {
                    agent: AgentRef::Producer(i),
                    price: (p.beliefs[comm::SKILLED_LABOR].est * 1.05).max(min_w),
                    qty: s_need,
                    tax_rate: 0.0,
                });
            }
        }

        for i in 0..self.developers.len() {
            let d = &self.developers[i];
            if d.target_build <= 0.05 {
                continue;
            }
            let mid = d.market_id;
            let cid = self.markets[mid].country_id;
            let min_w = self.countries[cid].min_wage;
            let steel_units = d.inv_steel / d.steel_per_unit.max(0.1);
            let build_cap = d.target_build.min(steel_units.max(d.target_build * 0.2));
            let l_need = (build_cap * d.labor_per_unit - d.inv_labor).max(0.0);
            if l_need > 1e-4 {
                self.markets[mid].bids[comm::MANUAL_LABOR].push(Order {
                    agent: AgentRef::Developer(i),
                    price: (d.beliefs[comm::MANUAL_LABOR].est * 1.04).max(min_w),
                    qty: l_need,
                    tax_rate: 0.0,
                });
            }
        }

        for mid in 0..self.markets.len() {
            self.clear_auction(mid, comm::MANUAL_LABOR);
            self.clear_auction(mid, comm::SKILLED_LABOR);
        }

        // Phase 2: Production & construction pipeline
        for p in &mut self.producers {
            if p.bankrupt || p.capacity <= 0.1 {
                continue;
            }
            let rcp = &RECIPES[p.recipe_id];
            let mut runs = p.capacity;
            if rcp.in_raw > 0.0 {
                runs = runs.min(p.inv[comm::RAW_MAT] / rcp.in_raw);
            }
            if rcp.in_steel > 0.0 {
                runs = runs.min(p.inv[comm::STEEL] / rcp.in_steel);
            }
            if rcp.in_manual > 0.0 {
                runs = runs.min(p.inv[comm::MANUAL_LABOR] / rcp.in_manual);
            }
            if rcp.in_skilled > 0.0 {
                runs = runs.min(p.inv[comm::SKILLED_LABOR] / rcp.in_skilled);
            }
            runs = runs.max(0.0);

            p.inv[comm::RAW_MAT] -= runs * rcp.in_raw;
            p.inv[comm::STEEL] -= runs * rcp.in_steel;
            p.inv[comm::MANUAL_LABOR] = 0.0;
            p.inv[comm::SKILLED_LABOR] = 0.0;
            p.inv[rcp.out_comm] += runs * rcp.out_qty * p.tfp;
            p.last_runs = runs;
        }

        for d in &mut self.developers {
            let max_s = d.inv_steel / d.steel_per_unit.max(0.1);
            let max_l = d.inv_labor / d.labor_per_unit.max(0.1);
            let started = d.target_build.min(max_s).min(max_l).max(0.0);
            if started > 1e-4 {
                d.inv_steel -= started * d.steel_per_unit;
                d.pipeline[3] += started;
            }
            d.inv_labor = 0.0;
        }

        // Phase 3: Goods & housing double auctions
        for i in 0..self.producers.len() {
            let p = &self.producers[i];
            if p.bankrupt {
                continue;
            }
            let rcp = &RECIPES[p.recipe_id];
            let mid = p.market_id;
            let tax_r = self.countries[self.markets[mid].country_id].tax_rate;

            let avail_out = p.inv[rcp.out_comm];
            if avail_out > 1e-4 {
                self.markets[mid].asks[rcp.out_comm].push(Order {
                    agent: AgentRef::Producer(i),
                    price: p.beliefs[rcp.out_comm].est * 0.96,
                    qty: avail_out,
                    tax_rate: tax_r,
                });
            }
            if rcp.in_raw > 0.0 {
                let want = (p.capacity * rcp.in_raw * 1.4 - p.inv[comm::RAW_MAT]).max(0.0);
                if want > 1e-4 {
                    self.markets[mid].bids[comm::RAW_MAT].push(Order {
                        agent: AgentRef::Producer(i),
                        price: p.beliefs[comm::RAW_MAT].est * 1.04,
                        qty: want,
                        tax_rate: 0.0,
                    });
                }
            }
            if rcp.in_steel > 0.0 {
                let want = (p.capacity * rcp.in_steel * 1.4 - p.inv[comm::STEEL]).max(0.0);
                if want > 1e-4 {
                    self.markets[mid].bids[comm::STEEL].push(Order {
                        agent: AgentRef::Producer(i),
                        price: p.beliefs[comm::STEEL].est * 1.04,
                        qty: want,
                        tax_rate: 0.0,
                    });
                }
            }
        }

        for i in 0..self.developers.len() {
            let d = &self.developers[i];
            let mid = d.market_id;
            let prop_tax = self.countries[self.markets[mid].country_id].tax_rate * 0.65;
            if d.avail_rent > 1e-4 {
                self.markets[mid].asks[comm::HOUSING].push(Order {
                    agent: AgentRef::Developer(i),
                    price: d.beliefs[comm::HOUSING].est * 0.94,
                    qty: d.avail_rent,
                    tax_rate: prop_tax,
                });
            }
            if d.target_build > 0.05 {
                let s_want = (d.target_build * d.steel_per_unit * 1.3 - d.inv_steel).max(0.0);
                if s_want > 1e-4 {
                    self.markets[mid].bids[comm::STEEL].push(Order {
                        agent: AgentRef::Developer(i),
                        price: d.beliefs[comm::STEEL].est * 1.05,
                        qty: s_want,
                        tax_rate: 0.0,
                    });
                }
            }
        }

        for i in 0..self.pops.len() {
            let h = &self.pops[i];
            let mid = h.market_id;
            let budget = h.cash * 0.78;
            if budget <= 1.0 {
                continue;
            }
            let f_p = h.beliefs[comm::FOOD].est * 1.05;
            let h_p = h.beliefs[comm::HOUSING].est * 1.08;
            let g_p = h.beliefs[comm::GOODS].est * 1.02;

            let f_qty = (h.size * 0.95).min((budget * 0.45) / f_p.max(0.5));
            let h_qty = (h.size * 0.95).min((budget * 0.30) / h_p.max(0.5));
            let g_qty = (h.size * 0.55).min((budget * 0.30) / g_p.max(0.5));

            if f_qty > 1e-4 {
                self.markets[mid].bids[comm::FOOD].push(Order { agent: AgentRef::Pop(i), price: f_p, qty: f_qty, tax_rate: 0.0 });
            }
            if h_qty > 1e-4 {
                self.markets[mid].bids[comm::HOUSING].push(Order { agent: AgentRef::Pop(i), price: h_p, qty: h_qty, tax_rate: 0.0 });
            }
            if g_qty > 1e-4 {
                self.markets[mid].bids[comm::GOODS].push(Order { agent: AgentRef::Pop(i), price: g_p, qty: g_qty, tax_rate: 0.0 });
            }
        }

        for i in 0..self.traders.len() {
            let t = &self.traders[i];
            let (ma, mb) = (t.market_a, t.market_b);
            let (ca, cb) = (self.markets[ma].currency_id, self.markets[mb].currency_id);
            let fx = self.fx.rate;
            for c in 0..4 {
                let pa_local = self.markets[ma].clearing_price[c];
                let pb_local = self.markets[mb].clearing_price[c];
                let pa_eur = if ca == curr::CHF { pa_local / fx } else { pa_local };
                let pb_eur = if cb == curr::CHF { pb_local / fx } else { pb_local };
                // Buy only while total stock is low, and never bid and ask in the same book.
                let stock = t.inv_a[c] + t.inv_b[c];
                let room = stock < 24.0;
                let buy_a = room && pb_eur > pa_eur + t.freight_eur * 1.1 && t.inv_a[c] < 24.0;
                let buy_b = room && pa_eur > pb_eur + t.freight_eur * 1.1 && t.inv_b[c] < 24.0;
                if t.inv_a[c] > 0.1 && !buy_a {
                    self.markets[ma].asks[c].push(Order { agent: AgentRef::Trader(i), price: pa_local * 0.94, qty: t.inv_a[c], tax_rate: t.tariff_ab });
                }
                if t.inv_b[c] > 0.1 && !buy_b {
                    self.markets[mb].asks[c].push(Order { agent: AgentRef::Trader(i), price: pb_local * 0.94, qty: t.inv_b[c], tax_rate: t.tariff_ab });
                }
                if buy_a {
                    self.markets[ma].bids[c].push(Order { agent: AgentRef::Trader(i), price: pa_local * 1.05, qty: 8.0, tax_rate: 0.0 });
                }
                if buy_b {
                    self.markets[mb].bids[c].push(Order { agent: AgentRef::Trader(i), price: pb_local * 1.05, qty: 8.0, tax_rate: 0.0 });
                }
            }
        }

        for mid in 0..self.markets.len() {
            for c in 0..5 {
                self.clear_auction(mid, c);
            }
        }

        // Phase 4: Freight shipping & FX clearing
        for i in 0..self.traders.len() {
            let (ma, mb) = (self.traders[i].market_a, self.traders[i].market_b);
            let (ca, cb) = (self.markets[ma].currency_id, self.markets[mb].currency_id);
            let fx = self.fx.rate;
            let freight_eur = self.traders[i].freight_eur;

            for c in 0..4 {
                let pa_eur = if ca == curr::CHF { self.markets[ma].clearing_price[c] / fx } else { self.markets[ma].clearing_price[c] };
                let pb_eur = if cb == curr::CHF { self.markets[mb].clearing_price[c] / fx } else { self.markets[mb].clearing_price[c] };
                let mut flow = 0.0;
                if pb_eur > pa_eur + freight_eur && self.traders[i].inv_a[c] > 0.2 {
                    let ship = (self.traders[i].inv_a[c] * 0.65).min(16.0);
                    let cost = ship * freight_eur;
                    if self.traders[i].cash_eur >= cost {
                        self.traders[i].cash_eur -= cost;
                        if let Some(pop) = self.pops.iter_mut().find(|h| h.market_id == ma && h.currency_id == curr::EUR) {
                            pop.cash += cost;
                        } else if let Some(pop) = self.pops.iter_mut().find(|h| h.currency_id == curr::EUR) {
                            pop.cash += cost;
                        }
                        self.traders[i].inv_a[c] -= ship;
                        self.traders[i].inv_b[c] += ship;
                        flow = ship;
                    }
                } else if pa_eur > pb_eur + freight_eur && self.traders[i].inv_b[c] > 0.2 {
                    let ship = (self.traders[i].inv_b[c] * 0.65).min(16.0);
                    let cost = ship * freight_eur;
                    if self.traders[i].cash_eur >= cost {
                        self.traders[i].cash_eur -= cost;
                        if let Some(pop) = self.pops.iter_mut().find(|h| h.market_id == mb && h.currency_id == curr::EUR) {
                            pop.cash += cost;
                        } else if let Some(pop) = self.pops.iter_mut().find(|h| h.currency_id == curr::EUR) {
                            pop.cash += cost;
                        }
                        self.traders[i].inv_b[c] -= ship;
                        self.traders[i].inv_a[c] += ship;
                        flow = -ship;
                    }
                }
                self.traders[i].net_flow_ab[c] = 0.85 * self.traders[i].net_flow_ab[c] + 0.15 * flow;
            }

            if ca != cb {
                let diff_eur = self.traders[i].cash_eur - 4000.0;
                if diff_eur > 50.0 {
                    let sell_q = (diff_eur * 0.65).min(self.traders[i].cash_eur * 0.70);
                    self.fx.asks.push(Order { agent: AgentRef::Trader(i), price: (self.fx.rate * 0.96).clamp(0.45, 2.50), qty: sell_q, tax_rate: 0.0 });
                } else if diff_eur < -50.0 {
                    let buy_q = (-diff_eur * 0.65).min((self.traders[i].cash_chf / self.fx.rate) * 0.75);
                    if buy_q > 10.0 {
                        self.fx.bids.push(Order { agent: AgentRef::Trader(i), price: (self.fx.rate * 1.04).clamp(0.45, 2.50), qty: buy_q, tax_rate: 0.0 });
                    }
                }
            }
        }

        for (i, cb) in self.cbs.iter().enumerate() {
            if cb.peg_active {
                let band = 0.005;
                if cb.chf_reserves > 100.0 {
                    self.fx.bids.push(Order { agent: AgentRef::CentralBank(i), price: cb.peg_target - band, qty: (cb.chf_reserves / cb.peg_target).min(1500.0), tax_rate: 0.0 });
                }
                if cb.eur_reserves > 100.0 {
                    self.fx.asks.push(Order { agent: AgentRef::CentralBank(i), price: cb.peg_target + band, qty: cb.eur_reserves.min(1500.0), tax_rate: 0.0 });
                }
            }
        }
        self.clear_fx_auction();

        // Phase 5: Pop SoL, fiscal recycling, scaling & greenfields
        for h in &mut self.pops {
            let lf = h.labor_force().max(1e-6);
            h.unemp_rate = (1.0 - (h.last_emp / lf)).clamp(0.0, 1.0);
            let f_pc = h.food_eaten / h.size.max(1.0);
            let h_pc = h.housing_used / h.size.max(1.0);
            let g_pc = h.goods_used / h.size.max(1.0);
            let target_sol = (1.5 + (f_pc / 0.85).min(1.0) * 8.0 + (h_pc / 0.90).min(1.0) * 5.0 + (g_pc * 14.0).sqrt() * 4.0).min(30.0);
            h.sol = 0.85 * h.sol + 0.15 * target_sol;
        }

        for c_idx in 0..self.countries.len() {
            let payout = self.countries[c_idx].treasury * 0.60;
            if payout > 1.0 {
                let total_sz: f64 = self.pops.iter().filter(|h| self.markets[h.market_id].country_id == c_idx).map(|h| h.size).sum();
                if total_sz > 0.0 {
                    self.countries[c_idx].treasury -= payout;
                    for h in &mut self.pops {
                        if self.markets[h.market_id].country_id == c_idx {
                            h.cash += payout * (h.size / total_sz);
                        }
                    }
                }
            }
        }

        // Monthly Developer dividends, Producer expansion/automation & Greenfield AI
        if self.tick % 4 == 0 {
            for d in &mut self.developers {
                let buf = d.housing_stock * 12.0;
                if d.cash > buf {
                    let div = (d.cash - buf) * 0.30;
                    d.cash -= div;
                    if let Some(pop) = self.pops.iter_mut().find(|h| h.market_id == d.market_id && h.labor_comm == comm::SKILLED_LABOR) {
                        pop.cash += div;
                    }
                }
            }

            for p in &mut self.producers {
                if p.bankrupt || p.capacity <= 0.1 {
                    continue;
                }
                let mid = p.market_id;
                let cur = p.currency_id;
                let scale = if cur == curr::CHF { self.fx.rate } else { 1.0 };
                let rcp = &RECIPES[p.recipe_id];

                let out_p = self.markets[mid].clearing_price[rcp.out_comm];
                let unit_cost = rcp.in_raw * self.markets[mid].clearing_price[comm::RAW_MAT]
                    + rcp.in_steel * self.markets[mid].clearing_price[comm::STEEL]
                    + rcp.in_manual * self.markets[mid].clearing_price[comm::MANUAL_LABOR]
                    + rcp.in_skilled * self.markets[mid].clearing_price[comm::SKILLED_LABOR];
                let margin = (out_p - unit_cost) / unit_cost.max(1.0);
                let util = p.last_runs / p.capacity.max(0.1);
                let hurdle = 0.08 + (self.banks[mid].lending_rate / 100.0) * 1.2;

                if util > 0.72 && margin > hurdle && p.capacity < 120.0 {
                    let add_k = (p.capacity * 0.12).max(2.0);
                    let capex = add_k * 22.0 * scale;
                    let b = &mut self.banks[mid];
                    if p.cash >= capex {
                        p.cash -= capex;
                        if let Some(pop) = self.pops.iter_mut().find(|h| h.market_id == mid && h.labor_comm == comm::MANUAL_LABOR) {
                            pop.cash += capex;
                        }
                        p.capacity += add_k;
                    } else if !b.credit_frozen {
                        let car_cap = b.car_lending_capacity();
                        if car_cap >= capex {
                            b.loans += capex;
                            net_credit[cur] += capex;
                            p.debt += capex;
                            if let Some(pop) = self.pops.iter_mut().find(|h| h.market_id == mid && h.labor_comm == comm::MANUAL_LABOR) {
                                pop.cash += capex;
                            }
                            p.capacity += add_k;
                        }
                    }
                }

                if let Some(auto_id) = rcp.auto_upgrade_to {
                    let retool_cost = rcp.retool_cost_eur * scale;
                    let w_s = self.markets[mid].clearing_price[comm::SKILLED_LABOR];
                    if w_s >= 10.0 * scale && margin > 0.12 && util > 0.65 && p.debt < p.capacity * 45.0 * scale {
                        let b = &mut self.banks[mid];
                        let can_fund = p.cash >= retool_cost
                            || (!b.credit_frozen && b.car_lending_capacity() >= retool_cost);
                        if can_fund {
                            if p.cash >= retool_cost {
                                p.cash -= retool_cost;
                            } else {
                                b.loans += retool_cost;
                                net_credit[cur] += retool_cost;
                                p.debt += retool_cost;
                            }
                            if let Some(pop) = self.pops.iter_mut().find(|h| h.market_id == mid && h.labor_comm == comm::SKILLED_LABOR) {
                                pop.cash += retool_cost;
                            }
                            p.recipe_id = auto_id;
                            p.was_automated = true;
                            self.automations_triggered += 1;
                        }
                    }
                }
            }

            for mid in 0..self.markets.len() {
                let active_firms = self.producers.iter().filter(|p| p.market_id == mid && !p.bankrupt).count();
                if active_firms >= 5 || self.banks[mid].credit_frozen {
                    continue;
                }
                let has_labor_slack = self.pops.iter().any(|h| h.market_id == mid && h.unemp_rate > 0.08);
                if !has_labor_slack {
                    continue;
                }
                let cur = self.markets[mid].currency_id;
                let scale = if cur == curr::CHF { self.fx.rate } else { 1.0 };
                let has_ore = self.markets[mid].has_ore;
                let has_arable = self.markets[mid].has_arable;

                let mut best_rid: Option<usize> = None;
                let mut best_margin = 0.25 + (self.banks[mid].lending_rate / 100.0) * 2.5;

                for (rid, rcp) in RECIPES.iter().enumerate() {
                    if (rcp.out_comm == comm::RAW_MAT && !has_ore) || (rcp.out_comm == comm::FOOD && !has_arable) {
                        continue;
                    }
                    let raw_ceil = COMMS[comm::RAW_MAT].init_price_eur * 9.0 * scale;
                    let stl_ceil = COMMS[comm::STEEL].init_price_eur * 9.0 * scale;
                    if (rcp.in_raw > 0.0 && self.markets[mid].clearing_price[comm::RAW_MAT] > raw_ceil)
                        || (rcp.in_steel > 0.0 && self.markets[mid].clearing_price[comm::STEEL] > stl_ceil)
                    {
                        continue;
                    }
                    let out_p = self.markets[mid].clearing_price[rcp.out_comm];
                    let cost = rcp.in_raw * self.markets[mid].clearing_price[comm::RAW_MAT]
                        + rcp.in_steel * self.markets[mid].clearing_price[comm::STEEL]
                        + rcp.in_manual * self.markets[mid].clearing_price[comm::MANUAL_LABOR]
                        + rcp.in_skilled * self.markets[mid].clearing_price[comm::SKILLED_LABOR];
                    let margin = (out_p - cost) / cost.max(1.0);
                    if margin > best_margin {
                        best_margin = margin;
                        best_rid = Some(rid);
                    }
                }

                if let Some(rid) = best_rid {
                    let init_k = 12.0;
                    let loan_amt = 650.0 * scale;
                    let b = &mut self.banks[mid];
                    if b.car_lending_capacity() >= loan_amt {
                        b.loans += loan_amt;
                        net_credit[cur] += loan_amt;
                        let id = self.producers.len();
                        self.producers.push(Producer {
                            id,
                            market_id: mid,
                            currency_id: cur,
                            recipe_id: rid,
                            capacity: init_k,
                            tfp: 1.05,
                            cash: loan_amt * 0.75,
                            debt: loan_amt,
                            inv: [0.0; NUM_COMMS],
                            beliefs: PriceBelief::default_array(scale),
                            last_runs: 0.0,
                            last_profit: 0.0,
                            distress_weeks: 0,
                            bankrupt: false,
                            is_greenfield: true,
                            was_automated: false,
                        });
                        if let Some(pop) = self.pops.iter_mut().find(|h| h.market_id == mid && h.labor_comm == comm::MANUAL_LABOR) {
                            pop.cash += loan_amt * 0.25;
                        }
                        self.greenfields_spawned += 1;
                    }
                }
            }
        }

        // Phase 6: Exact zero-vault M1 conservation audit
        for cur in 0..NUM_CURRS {
            self.cum_credit[cur] += net_credit[cur];
            let res = (self.total_m1(cur) - (self.init_m1[cur] + self.cum_credit[cur])).abs();
            if res > self.max_res[cur] {
                self.max_res[cur] = res;
            }
        }
    }

    pub fn seed_three_markets(peg_active: bool) -> Self {
        let init_fx = 1.20;
        let countries = vec![
            Country { id: 0, name: "Germany",     currency_id: curr::EUR, tax_rate: 0.14, min_wage: 8.5,  tariff_rate: 0.0,  treasury: 1200.0 },
            Country { id: 1, name: "France",      currency_id: curr::EUR, tax_rate: 0.16, min_wage: 9.5,  tariff_rate: 0.0,  treasury: 1000.0 },
            Country { id: 2, name: "Switzerland", currency_id: curr::CHF, tax_rate: 0.10, min_wage: 21.6, tariff_rate: 0.05, treasury: 1500.0 },
        ];
        let mk_prices = |scale: f64| {
            let mut p = [0.0; NUM_COMMS];
            for c in 0..NUM_COMMS { p[c] = COMMS[c].init_price_eur * scale; }
            p
        };
        let markets = vec![
            MarketArea { id: 0, name: "Ruhr (DE)",      country_id: 0, currency_id: curr::EUR, clearing_price: mk_prices(1.0),     last_vol: [0.0; NUM_COMMS], bids: Default::default(), asks: Default::default(), has_ore: true,  has_arable: false },
            MarketArea { id: 1, name: "Aquitaine (FR)", country_id: 1, currency_id: curr::EUR, clearing_price: mk_prices(1.0),     last_vol: [0.0; NUM_COMMS], bids: Default::default(), asks: Default::default(), has_ore: false, has_arable: true  },
            MarketArea { id: 2, name: "Zurich (CH)",    country_id: 2, currency_id: curr::CHF, clearing_price: mk_prices(init_fx), last_vol: [0.0; NUM_COMMS], bids: Default::default(), asks: Default::default(), has_ore: false, has_arable: false },
        ];

        let mut producers = Vec::new();
        let mut add_p = |mid: usize, rid: usize, cap: f64, tfp: f64, cash_m: f64| {
            let cur = markets[mid].currency_id;
            let scale = if cur == curr::CHF { init_fx } else { 1.0 };
            producers.push(Producer {
                id: producers.len(), market_id: mid, currency_id: cur, recipe_id: rid, capacity: cap, tfp,
                cash: cash_m * scale, debt: 0.0, inv: [12.0; NUM_COMMS], beliefs: PriceBelief::default_array(scale),
                last_runs: 0.0, last_profit: 0.0, distress_weeks: 0, bankrupt: false, is_greenfield: false, was_automated: false,
            });
        };
        add_p(0, 0, 56.0, 1.25, 950.0);
        add_p(0, 2, 36.0, 1.15, 850.0);
        add_p(0, 3, 30.0, 1.10, 850.0);
        add_p(1, 1, 88.0, 1.35, 950.0);
        add_p(1, 2, 16.0, 1.00, 650.0);
        add_p(1, 3, 20.0, 1.00, 650.0);
        add_p(2, 2, 12.0, 1.05, 750.0);
        add_p(2, 3, 32.0, 1.48, 1050.0);

        let mut pops = Vec::new();
        let mut add_pop = |mid: usize, labor_comm: usize, size: f64, workforce_ratio: f64| {
            let cur = markets[mid].currency_id;
            let scale = if cur == curr::CHF { init_fx } else { 1.0 };
            let init_w = COMMS[labor_comm].init_price_eur * scale;
            let lf = size * workforce_ratio;
            pops.push(Pop {
                id: pops.len(), market_id: mid, currency_id: cur, labor_comm, size, workforce_ratio,
                cash: lf * init_w * 4.0, deposits: 0.0, beliefs: PriceBelief::default_array(scale),
                last_wage: init_w, last_emp: lf * 0.9, unemp_rate: 0.10, sol: 10.0,
                food_eaten: 0.0, goods_used: 0.0, housing_used: 0.0,
            });
        };
        add_pop(0, comm::MANUAL_LABOR,  48.0, 0.78);
        add_pop(0, comm::SKILLED_LABOR, 52.0, 0.84);
        add_pop(1, comm::MANUAL_LABOR,  54.0, 0.75);
        add_pop(1, comm::SKILLED_LABOR, 30.0, 0.82);
        add_pop(2, comm::MANUAL_LABOR,  10.0, 0.80);
        add_pop(2, comm::SKILLED_LABOR, 38.0, 0.86);

        let traders = vec![
            Trader { id: 0, market_a: 0, market_b: 1, cash_eur: 4500.0, cash_chf: 0.0,    inv_a: [4.0; 4], inv_b: [4.0; 4], net_flow_ab: [0.0; 4], tariff_ab: 0.0,  freight_eur: 0.8 },
            Trader { id: 1, market_a: 0, market_b: 2, cash_eur: 4500.0, cash_chf: 5400.0, inv_a: [4.0; 4], inv_b: [4.0; 4], net_flow_ab: [0.0; 4], tariff_ab: 0.03, freight_eur: 1.0 },
            Trader { id: 2, market_a: 1, market_b: 2, cash_eur: 4500.0, cash_chf: 5400.0, inv_a: [4.0; 4], inv_b: [4.0; 4], net_flow_ab: [0.0; 4], tariff_ab: 0.03, freight_eur: 1.0 },
        ];
        let developers = vec![
            Developer { id: 0, market_id: 0, currency_id: curr::EUR, housing_stock: 80.0, land_cap: 140.0, avail_rent: 80.0, house_price: 120.0, steel_per_unit: 2.6, labor_per_unit: 2.0, inv_steel: 10.0, inv_labor: 0.0, pipeline: [0.0; 4], target_build: 0.0, units_built: 0.0, cash: 320.0, debt: 0.0, distress_weeks: 0, bankrupt: false, beliefs: PriceBelief::default_array(1.0) },
            Developer { id: 1, market_id: 1, currency_id: curr::EUR, housing_stock: 72.0, land_cap: 145.0, avail_rent: 72.0, house_price: 110.0, steel_per_unit: 2.6, labor_per_unit: 2.0, inv_steel: 10.0, inv_labor: 0.0, pipeline: [0.0; 4], target_build: 0.0, units_built: 0.0, cash: 300.0, debt: 0.0, distress_weeks: 0, bankrupt: false, beliefs: PriceBelief::default_array(1.0) },
            Developer { id: 2, market_id: 2, currency_id: curr::CHF, housing_stock: 34.0, land_cap: 45.0,  avail_rent: 34.0, house_price: 180.0, steel_per_unit: 2.8, labor_per_unit: 2.2, inv_steel: 10.0, inv_labor: 0.0, pipeline: [0.0; 4], target_build: 0.0, units_built: 0.0, cash: 420.0, debt: 0.0, distress_weeks: 0, bankrupt: false, beliefs: PriceBelief::default_array(init_fx) },
        ];
        let banks = vec![
            Bank { id: 0, market_id: 0, currency_id: curr::EUR, name: "Ruhr Commercial Bank",      deposits: 0.0, loans: 0.0, equity: 4200.0, lending_rate: 2.2, deposit_rate: 0.2, npl_cum: 0.0, credit_frozen: false },
            Bank { id: 1, market_id: 1, currency_id: curr::EUR, name: "Aquitaine Commercial Bank", deposits: 0.0, loans: 0.0, equity: 3800.0, lending_rate: 2.2, deposit_rate: 0.2, npl_cum: 0.0, credit_frozen: false },
            Bank { id: 2, market_id: 2, currency_id: curr::CHF, name: "Zurich Commercial Bank",    deposits: 0.0, loans: 0.0, equity: 5200.0, lending_rate: 2.1, deposit_rate: 0.1, npl_cum: 0.0, credit_frozen: false },
        ];
        let cbs = vec![
            CentralBank { currency_id: curr::EUR, name: "ECB", policy_rate: 0.25, peg_active: false, peg_target: 1.20, eur_reserves: 0.0, chf_reserves: 0.0 },
            CentralBank { currency_id: curr::CHF, name: "SNB", policy_rate: 0.10, peg_active, peg_target: 1.20, eur_reserves: 10_000.0, chf_reserves: 12_000.0 },
        ];

        let mut w = Self {
            tick: 0, countries, markets, producers, pops, traders, developers, banks, cbs,
            fx: FxMarket { rate: init_fx, bids: Vec::new(), asks: Vec::new() },
            init_m1: [0.0; NUM_CURRS], cum_credit: [0.0; NUM_CURRS], max_res: [0.0; NUM_CURRS],
            greenfields_spawned: 0, automations_triggered: 0, bankruptcies: 0,
        };
        w.init_m1[curr::EUR] = w.total_m1(curr::EUR);
        w.init_m1[curr::CHF] = w.total_m1(curr::CHF);
        w
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_vault_m1_conservation_holds_over_20_weeks() {
        let mut w = World::seed_three_markets(false);
        for _ in 0..20 {
            w.step_tick();
        }
        assert!(w.max_res[curr::EUR] < 1e-8);
        assert!(w.max_res[curr::CHF] < 1e-8);
    }

    #[test]
    fn bank_loans_equal_sum_of_borrower_debt_every_tick() {
        let mut w = World::seed_three_markets(false);
        for _ in 0..40 {
            w.step_tick();
            for b in &w.banks {
                let prod_debt: f64 = w.producers.iter()
                    .filter(|p| p.market_id == b.market_id)
                    .map(|p| p.debt)
                    .sum();
                let dev_debt: f64 = w.developers.iter()
                    .filter(|d| d.market_id == b.market_id)
                    .map(|d| d.debt)
                    .sum();
                assert!(
                    (b.loans - (prod_debt + dev_debt)).abs() < 1e-6,
                    "Bank {} loans {} != borrower debt {}",
                    b.name, b.loans, prod_debt + dev_debt
                );
            }
        }
    }

    #[test]
    fn developer_capitalizes_unpaid_interest_and_defaults_after_8_weeks() {
        let mut w = World::seed_three_markets(false);
        let d_id = 0;
        w.developers[d_id].cash = 0.0;
        w.developers[d_id].debt = 1000.0;
        w.banks[0].loans = 1000.0;
        let init_loans = w.banks[0].loans;

        // Tick 1: unpaid interest must be capitalized into both d.debt and b.loans
        w.step_tick();
        assert!(w.developers[d_id].debt > init_loans || w.developers[d_id].distress_weeks > 0);
        assert!((w.banks[0].loans - w.developers[d_id].debt - w.producers.iter().filter(|p| p.market_id == 0).map(|p| p.debt).sum::<f64>()).abs() < 1e-6);

        // Force 8 missed weeks -> developer must default and waive debt once
        for _ in 0..8 {
            w.developers[d_id].cash = 0.0;
            w.step_tick();
        }
        assert!(w.developers[d_id].bankrupt);
        assert_eq!(w.developers[d_id].debt, 0.0);
    }

    #[test]
    fn loan_invariant_holds_in_all_scenarios() {
        for scenario in 0..4 {
            let mut w = World::seed_three_markets(scenario == 1);
            for tick in 1..=100 {
                if tick == 21 && scenario == 2 {
                    w.producers[0].capacity *= 0.30;
                }
                if tick == 21 && scenario == 3 {
                    w.cbs[curr::EUR].policy_rate += 5.0;
                }
                w.step_tick();
                for b in &w.banks {
                    let owed: f64 = w.producers.iter().filter(|p| p.market_id == b.market_id).map(|p| p.debt).sum::<f64>()
                        + w.developers.iter().filter(|d| d.market_id == b.market_id).map(|d| d.debt).sum::<f64>();
                    assert!((b.loans - owed).abs() < 1e-6, "scenario {} tick {} {}: {} != {}", scenario, tick, b.name, b.loans, owed);
                }
            }
        }
    }

    #[test]
    fn defaulted_developer_homes_stay_rentable() {
        let mut w = World::seed_three_markets(false);
        w.developers[0].bankrupt = true;
        w.step_tick();
        assert!(w.markets[0].last_vol[crate::comm::HOUSING] > 0.0);
    }
}
