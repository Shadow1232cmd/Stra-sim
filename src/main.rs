use stra_sim::world::World;
use stra_sim::{comm, curr};

fn main() {
    let mut flt = World::seed_three_markets(false);
    let mut peg = World::seed_three_markets(true);
    let mut shock_mine = World::seed_three_markets(false);
    let mut shock_ecb = World::seed_three_markets(false);

    // 1. Run 20-week warmup & log sector cash distribution (Item 5: Diagnosis)
    println!("--- 0. EARLY-TICK HEALTH TRACE & SECTOR CASH (Control) ---");
    for w in 1..=20 {
        flt.step_tick();
        peg.step_tick();
        shock_mine.step_tick();
        shock_ecb.step_tick();
        if matches!(w, 1 | 2 | 5 | 10 | 20) {
            let pop_cash: f64 = flt.pops.iter().map(|h| h.cash + h.deposits).sum();
            let prod_cash: f64 = flt.producers.iter().map(|p| p.cash).sum();
            let dev_cash: f64 = flt.developers.iter().map(|d| d.cash).sum();
            let tr_cash: f64 = flt.traders.iter().map(|t| t.cash_eur + t.cash_chf).sum();
            let treas_cash: f64 = flt.countries.iter().map(|c| c.treasury).sum();
            let bank_eq: f64 = flt.banks.iter().map(|b| b.equity).sum();
            let avg_unemp: f64 = flt.pops.iter().map(|h| h.unemp_rate).sum::<f64>()
                / flt.pops.len().max(1) as f64;
            println!(
                "Wk {:>2} | Pops:{:>7.0} | Prod:{:>7.0} | Dev:{:>6.0} | Trad:{:>7.0} | Treas:{:>6.0} | BankEq:{:>6.0} | Unemp:{:>4.1}%",
                w, pop_cash, prod_cash, dev_cash, tr_cash, treas_cash, bank_eq, avg_unemp * 100.0
            );
        }
    }

    // 2. Apply counterfactual shocks at Week 20
    shock_mine.producers[0].capacity *= 0.30;    // Ruhr Mine -70%
    shock_ecb.cbs[curr::EUR].policy_rate += 5.0; // ECB +500 bps

    for _ in 20..100 {
        flt.step_tick();
        peg.step_tick();
        shock_mine.step_tick();
        shock_ecb.step_tick();
    }

    let max_eur_res = flt.max_res[curr::EUR]
        .max(peg.max_res[curr::EUR])
        .max(shock_mine.max_res[curr::EUR])
        .max(shock_ecb.max_res[curr::EUR]);
    let max_chf_res = flt.max_res[curr::CHF]
        .max(peg.max_res[curr::CHF])
        .max(shock_mine.max_res[curr::CHF])
        .max(shock_ecb.max_res[curr::CHF]);

    println!("=========================================================================");
    println!(" STRA-SIM — FULL-STACK VERIFICATION SCORECARD (WEEK 100)                 ");
    println!("=========================================================================");
    println!(
        "EUR M1: Init={:.1} | Final={:.1} | NetCredit={:+.1} | Max Residual={:.12}",
        flt.init_m1[curr::EUR],
        flt.total_m1(curr::EUR),
        flt.cum_credit[curr::EUR],
        max_eur_res
    );
    println!(
        "CHF M1: Init={:.1} | Final={:.1} | NetCredit={:+.1} | Max Residual={:.12}",
        flt.init_m1[curr::CHF],
        flt.total_m1(curr::CHF),
        flt.cum_credit[curr::CHF],
        max_chf_res
    );

    println!("\n--- 1. LOCAL CURRENCY CLEARING PRICES (Week 100 Floating FX) ---");
    println!(
        "{:<16} | Curr | {:>7} | {:>7} | {:>7} | {:>7} | {:>7} | {:>8} | {:>9}",
        "Market Area", "RawMat", "Food", "Steel", "Goods", "Rent", "Manual W", "Skilled W"
    );
    for m in &flt.markets {
        let code = if m.currency_id == curr::EUR { "EUR" } else { "CHF" };
        let p = &m.clearing_price;
        println!(
            "{:<16} |  {} | {:>7.2} | {:>7.2} | {:>7.2} | {:>7.2} | {:>7.2} | {:>8.2} | {:>9.2}",
            m.name, code, p[0], p[1], p[2], p[3], p[4], p[5], p[6]
        );
    }

    println!("\n--- 2. EMERGENT SPATIAL TRADE FLOWS (Net Units/wk, A -> B) ---");
    for t in &flt.traders {
        println!(
            "{:<14} <-> {:<14} | Raw:{:>+6.1} | Food:{:>+6.1} | Steel:{:>+6.1} | Goods:{:>+6.1}",
            flt.markets[t.market_a].name,
            flt.markets[t.market_b].name,
            t.net_flow_ab[0],
            t.net_flow_ab[1],
            t.net_flow_ab[2],
            t.net_flow_ab[3]
        );
    }

    println!("\n--- 3. COMMERCIAL BANKS & ENDOGENOUS CREDIT (Week 100 Floating FX) ---");
    for b in &flt.banks {
        let cur = if b.currency_id == curr::EUR { "EUR" } else { "CHF" };
        let car = b.car() * 100.0;
        println!(
            "{:<26} ({}) | Dep:{:>7.0} | Loans:{:>7.0} | Eq:{:>6.0} | CAR:{:>5.1}% | Rate:{:>4.1}% | NPLs:{:>5.0} | Frozen:{}",
            b.name, cur, b.deposits, b.loans, b.equity, car, b.lending_rate, b.npl_cum, b.credit_frozen
        );
    }

    println!("\n--- 4. HOUSING, RENTS & DEVELOPER CONSTRUCTION (Week 100 Floating FX) ---");
    for d in &flt.developers {
        let m = &flt.markets[d.market_id];
        let code = if d.currency_id == curr::EUR { "EUR" } else { "CHF" };
        let occ = (d.housing_stock / d.land_cap.max(1.0)) * 100.0;
        let rent_local = m.clearing_price[comm::HOUSING];
        let rent_eur = if d.currency_id == curr::CHF {
            rent_local / flt.fx.rate
        } else {
            rent_local
        };
        println!(
            "{:<16} ({}) | Stock:{:>5.1}/{:>5.0} ({:>4.0}% Cap) | Rent:{:>5.2} ({:>5.2} EUR) | Built:{:>5.1} | Debt:{:>6.0} | Bankrupt:{}",
            m.name, code, d.housing_stock, d.land_cap, occ, rent_local, rent_eur, d.units_built, d.debt, d.bankrupt
        );
    }

    println!("\n--- 5. POP DEMOGRAPHICS & WORKFORCE PARTICIPATION (Week 100 Floating FX) ---");
    for h in &flt.pops {
        let m_name = flt.markets[h.market_id].name;
        let l_name = if h.labor_comm == comm::MANUAL_LABOR { "Manual " } else { "Skilled" };
        println!(
            "{:<15} | {} | Pop:{:>5.1} | LF:{:>5.1} ({:>4.0}%) | Emp:{:>5.1} | Unemp:{:>5.1}% | SoL:{:>5.2}",
            m_name, l_name, h.size, h.labor_force(), h.workforce_ratio * 100.0, h.last_emp, h.unemp_rate * 100.0, h.sol
        );
    }

    let base_ruhr_steel_p = flt.markets[0].clearing_price[comm::STEEL];
    let mine_ruhr_steel_p = shock_mine.markets[0].clearing_price[comm::STEEL];
    let base_steel_runs = flt.producers[1].last_runs;
    let mine_steel_runs = shock_mine.producers[1].last_runs;
    let base_eur_loans = flt.banks[0].loans + flt.banks[1].loans;
    let ecb_eur_loans = shock_ecb.banks[0].loans + shock_ecb.banks[1].loans;
    let eu_hp_flt = 0.5 * (flt.developers[0].house_price + flt.developers[1].house_price);
    let eu_hp_ecb = 0.5 * (shock_ecb.developers[0].house_price + shock_ecb.developers[1].house_price);
    let eu_rent_flt = 0.5 * (flt.markets[0].clearing_price[comm::HOUSING] + flt.markets[1].clearing_price[comm::HOUSING]);
    let eu_rent_ecb = 0.5 * (shock_ecb.markets[0].clearing_price[comm::HOUSING] + shock_ecb.markets[1].clearing_price[comm::HOUSING]);
    let eu_pr_flt = eu_hp_flt / eu_rent_flt.max(0.1);
    let eu_pr_ecb = eu_hp_ecb / eu_rent_ecb.max(0.1);
    let eu_built_flt = flt.developers[0].units_built + flt.developers[1].units_built;
    let eu_built_ecb = shock_ecb.developers[0].units_built + shock_ecb.developers[1].units_built;

    // Item 3: Stricter invariant checks
    // Fails if nobody is employed, so it cannot pass on an empty set.
    let zh_employed: Vec<_> = flt.pops.iter().filter(|h| h.market_id == 2 && h.last_emp > 1e-4).collect();
    let min_wage_ok = !zh_employed.is_empty()
        && zh_employed.iter().all(|h| h.last_wage >= flt.countries[2].min_wage - 1e-4);
    let zh_food_imp = flt.traders[1].net_flow_ab[1] + flt.traders[2].net_flow_ab[1];
    let peg_active = (peg.cbs[1].eur_reserves - 10_000.0).abs() > 100.0
        && (peg.fx.rate - peg.cbs[1].peg_target).abs() <= 0.015;
    let ruhr_rent_eur = flt.markets[0].clearing_price[comm::HOUSING];
    let aq_rent_eur = flt.markets[1].clearing_price[comm::HOUSING];
    let zh_rent_eur = flt.markets[2].clearing_price[comm::HOUSING] / flt.fx.rate;
    let fx_not_clamped = flt.fx.rate > 0.46 && flt.fx.rate < 2.49;
    let tot_built_flt: f64 = flt.developers.iter().map(|d| d.units_built).sum();
    let wf_ok = flt
        .pops
        .iter()
        .all(|h| h.labor_force() < h.size && h.last_emp <= h.labor_force() + 1e-6);

    let checks: [(&str, bool); 12] = [
        ("1. EUR Zero-Vault Endogenous M1 Conservation (<1e-8)", max_eur_res < 1e-8),
        ("2. CHF Zero-Vault Endogenous M1 Conservation (<1e-8)", max_chf_res < 1e-8),
        ("3. Swiss Minimum Wage Floor Enforced in Labor Auction", min_wage_ok),
        ("4. Spatial Arbitrage Feeds Farm-Less Zurich (Food > 0)", zh_food_imp > 1.0 && flt.pops[5].sol > 6.0),
        ("5. Endogenous Commercial Bank Credit Active (Loans > 0)", base_eur_loans > 1_000.0),
        ("6. Two-Sided SNB 1.20 FX Peg Actively Defends Rate (In Band)", peg_active),
        ("7. Physical Mine -70% Shock Raises Steel & Cuts Runs", mine_ruhr_steel_p > base_ruhr_steel_p && mine_steel_runs < base_steel_runs),
        ("8. ECB +500 bps Hike Raises Bank Rate & Cuts EUR Loans", shock_ecb.banks[0].lending_rate > flt.banks[0].lending_rate && ecb_eur_loans < base_eur_loans),
        ("9. Tight Zurich Zoning Raises Rent Above DE & FR (FX Unclamped)", fx_not_clamped && zh_rent_eur > ruhr_rent_eur && zh_rent_eur > aq_rent_eur),
        ("10. Developers Physically Build Housing (Steel + Labor)", tot_built_flt > 1.0),
        ("11. ECB +500 bps Hike Cuts P/R Multiple & Construction", eu_pr_ecb < eu_pr_flt && eu_built_ecb < eu_built_flt),
        ("12. Pop Workforce Ratio Caps Labor Supply", wf_ok),
    ];

    println!("\n--- 6. FULL-STACK INVARIANT SCORECARD ---");
    let mut passed = 0;
    for (label, ok) in checks {
        if ok {
            passed += 1;
        }
        println!("  [{}] {}", if ok { "PASS" } else { "FAIL" }, label);
    }
    println!("OVERALL: {}/{} INVARIANTS PASSED", passed, checks.len());

    // Plausibility warning (not gated). The 15% ceiling is a placeholder.
    let force: f64 = flt.pops.iter().map(|h| h.labor_force()).sum();
    let employed: f64 = flt.pops.iter().map(|h| h.last_emp).sum();
    let unemp = 100.0 * (1.0 - employed / force);
    if unemp > 15.0 {
        println!("WARNING: unemployment at week 100 is {:.1}%", unemp);
    }

    // Item 3: Exit non-zero if any check fails
    if passed != checks.len() {
        std::process::exit(1);
    }
}
