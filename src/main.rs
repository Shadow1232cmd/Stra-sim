use stra_sim::world::World;
use stra_sim::{comm, curr};

fn main() {
    // 1. Seed the four parallel simulation branches
    let mut flt = World::seed_three_markets(false);
    let mut peg = World::seed_three_markets(true);
    let mut shock_mine = World::seed_three_markets(false);
    let mut shock_ecb = World::seed_three_markets(false);

    // 2. Run 20-week warmup before applying counterfactual shocks
    println!("--- 0. EARLY-TICK HEALTH TRACE (Control, Ruhr & Aquitaine) ---");
    for w in 1..=20 {
        flt.step_tick();
        peg.step_tick();
        shock_mine.step_tick();
        shock_ecb.step_tick();
        if matches!(w, 1 | 2 | 5 | 10 | 20) {
            let rp = &flt.markets[0].clearing_price;
            let ap = &flt.markets[1].clearing_price;
            println!(
                "Wk {:>2} | Ruhr Raw:{:>6.2} Food:{:>6.2} Stl:{:>5.2} Gds:{:>6.2} Unemp:{:>4.0}% | Aq Raw:{:>6.2} Food:{:>6.2} Unemp:{:>4.0}% | MineRuns:{:>4.1}",
                w,
                rp[comm::RAW_MAT],
                rp[comm::FOOD],
                rp[comm::STEEL],
                rp[comm::GOODS],
                flt.pops[0].unemp_rate * 100.0,
                ap[comm::RAW_MAT],
                ap[comm::FOOD],
                flt.pops[2].unemp_rate * 100.0,
                flt.producers[0].last_runs
            );
        }
    }

    // 3. Apply shocks at Week 20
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
    println!(" STRA-SIM — FULL-STACK VERIFICATION (MODULAR CARGO BUILD)             ");
    println!("=========================================================================");
    println!(
        "EUR M1: Init={:.1} | Final={:.1} | NetCredit={:+.1} | Max Residual={:.12}",
        flt.init_m1[0], flt.total_m1(0), flt.cum_credit[0], max_eur_res
    );
    println!(
        "CHF M1: Init={:.1} | Final={:.1} | NetCredit={:+.1} | Max Residual={:.12}",
        flt.init_m1[1], flt.total_m1(1), flt.cum_credit[1], max_chf_res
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
        let car = if b.loans > 1.0 { (b.equity / b.loans) * 100.0 } else { 99.9 };
        println!(
            "{:<26} ({}) | Dep:{:>7.0} | Loans:{:>7.0} | Eq:{:>6.0} | CAR:{:>5.1}% | Rate:{:>4.1}% | NPLs:{:>5.0} | Frozen:{}",
            b.name, cur, b.deposits, b.loans, b.equity, car, b.lending_rate, b.npl_cum, b.credit_frozen
        );
    }

    println!("\n--- 4. POP DEMOGRAPHICS & WORKFORCE PARTICIPATION (Week 100 Floating FX) ---");
    for h in &flt.pops {
        let m_name = flt.markets[h.market_id].name;
        let l_name = if h.labor_comm == comm::MANUAL_LABOR { "Manual " } else { "Skilled" };
        println!(
            "{:<15} | {} | Pop:{:>5.1} | LF:{:>5.1} ({:>4.0}%) | Emp:{:>5.1} | Unemp:{:>5.1}% | Dep:{:>4.1} | SoL:{:>5.2}",
            m_name,
            l_name,
            h.size,
            h.labor_force(),
            h.workforce_ratio * 100.0,
            h.last_emp,
            h.unemp_rate * 100.0,
            h.dependents(),
            h.sol
        );
    }

    let ch_exp_flt = -(flt.traders[1].net_flow_ab[3] + flt.traders[2].net_flow_ab[3]);
    let ch_exp_peg = -(peg.traders[1].net_flow_ab[3] + peg.traders[2].net_flow_ab[3]);
    println!("\n--- 5. FLOATING FX vs TWO-SIDED SNB 1.20 PEG (Week 100) ---");
    println!(
        "Floating FX  | EUR/CHF: {:.4} | SNB EUR Res: {:>7.0}         | CH Goods Exp:{:>5.1}/wk | ZH SoL:{:>5.2}",
        flt.fx.rate, flt.cbs[1].eur_reserves, ch_exp_flt, flt.pops[5].sol
    );
    println!(
        "SNB 1.20 Peg | EUR/CHF: {:.4} | SNB EUR Res: {:>7.0} ({:>+6.0}) | CH Goods Exp:{:>5.1}/wk | ZH SoL:{:>5.2}",
        peg.fx.rate,
        peg.cbs[1].eur_reserves,
        peg.cbs[1].eur_reserves - 10_000.0,
        ch_exp_peg,
        peg.pops[5].sol
    );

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

    let min_wage_ok = flt.markets[2].clearing_price[comm::MANUAL_LABOR] >= flt.countries[2].min_wage - 1e-4;
    let zh_food_imp = flt.traders[1].net_flow_ab[1] + flt.traders[2].net_flow_ab[1];
    let peg_active = (peg.cbs[1].eur_reserves - 10_000.0).abs() > 100.0;
    let ruhr_rent_eur = flt.markets[0].clearing_price[comm::HOUSING];
    let aq_rent_eur = flt.markets[1].clearing_price[comm::HOUSING];
    let zh_rent_eur = flt.markets[2].clearing_price[comm::HOUSING] / flt.fx.rate;
    let tot_built_flt: f64 = flt.developers.iter().map(|d| d.units_built).sum();
    let wf_ok = flt.pops.iter().all(|h| h.labor_force() < h.size && h.last_emp <= h.labor_force() + 1e-6);

    let checks: [(&str, bool); 11] = [
        ("1. EUR Zero-Vault Endogenous M1 Conservation (<1e-8)", max_eur_res < 1e-8),
        ("2. CHF Zero-Vault Endogenous M1 Conservation (<1e-8)", max_chf_res < 1e-8),
        ("3. Swiss Minimum Wage Floor Enforced in Labor Auction", min_wage_ok),
        ("4. Spatial Arbitrage Feeds Farm-Less Zurich (Food > 0)", zh_food_imp > 1.0 && flt.pops[5].sol > 6.0),
        ("5. Endogenous Commercial Bank Credit Active (Loans > 0)", base_eur_loans > 1_000.0),
        ("6. Two-Sided SNB 1.20 FX Peg Actively Defends Rate", peg_active),
        ("7. Physical Mine -70% Shock Raises Steel & Cuts Runs", mine_ruhr_steel_p > base_ruhr_steel_p && mine_steel_runs < base_steel_runs),
        ("8. ECB +500 bps Hike Raises Bank Rate & Cuts EUR Loans", shock_ecb.banks[0].lending_rate > flt.banks[0].lending_rate && ecb_eur_loans < base_eur_loans),
        ("9. Tight Zurich Zoning Raises Rent Above DE & FR (EUR)", zh_rent_eur > ruhr_rent_eur && zh_rent_eur > aq_rent_eur),
        ("10. Developers Physically Build Housing (Steel + Labor)", tot_built_flt > 1.0),
        ("11. ECB +500 bps Hike Cuts P/R Multiple & Construction", eu_pr_ecb < eu_pr_flt && eu_built_ecb < eu_built_flt),
    ];

    println!("\n--- 6. FULL-STACK INVARIANT SCORECARD ---");
    let mut passed = 0;
    for (label, ok) in checks {
        if ok {
            passed += 1;
        }
        println!("  [{}] {}", if ok { "PASS" } else { "FAIL" }, label);
    }
    println!("  [{}] 12. Pop Workforce Ratio Caps Labor Supply", if wf_ok { "PASS" } else { "FAIL" });
    if wf_ok {
        passed += 1;
    }
    println!("OVERALL: {}/12 INVARIANTS PASSED", passed);
}
