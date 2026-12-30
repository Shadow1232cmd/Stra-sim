Stra-sim

An emergent multi-currency macroeconomic simulation engine in zero-dependency Rust.

Core Architecture

Zero-Vault Endogenous M1 Conservation: Strict stock-flow accounting (ΔM1 == NetCredit) verified to < 1e-8 across every currency and shock branch.

Double-Auction Markets: Uniform clearing for goods, housing, labor, and EUR/CHF FX.

Endogenous Banking: Commercial banks with Basel CAR constraints, lending spreads, NPL write-offs, and credit freezes.

Spatial Trade & Firms: Cross-currency arbitrage, autonomous automation recipe switching, and greenfield entry.

Central Bank Pegs: Two-sided FX peg defense (e.g., SNB 1.20 EUR/CHF).

Quick Start

git clone https://github.com/Shadow1232cmd/Stra-sim.git
cd Stra-sim
cargo run

Planned Module Layout

src/
├── lib.rs         # Public exports, constants, commodity & recipe tables
├── market.rs      # OrderBook, PriceBelief, double-auction & FX clearing
├── bank.rs        # Bank, CentralBank, Basel CAR, NPLs, credit freeze
├── pop.rs         # Pop demographics, workforce ratio, dependents, SoL
├── world.rs       # World state, step_tick, seed_three_markets
└── main.rs        # Verification scorecard CLI
