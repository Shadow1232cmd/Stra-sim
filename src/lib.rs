pub mod market;
pub mod pop;
pub mod world;

pub const NUM_COMMS: usize = 7;
pub const NUM_CURRS: usize = 2;

pub mod comm {
    pub const RAW_MAT: usize = 0;
    pub const FOOD: usize = 1;
    pub const STEEL: usize = 2;
    pub const GOODS: usize = 3;
    pub const HOUSING: usize = 4;
    pub const MANUAL_LABOR: usize = 5;
    pub const SKILLED_LABOR: usize = 6;
}

pub mod curr {
    pub const EUR: usize = 0;
    pub const CHF: usize = 1;
}

#[derive(Clone, Copy, Debug)]
pub struct CommDef {
    pub id: usize,
    pub name: &'static str,
    pub init_price_eur: f64,
    pub tradable: bool,
}

pub const COMMS: [CommDef; NUM_COMMS] = [
    CommDef { id: 0, name: "RawMat",   init_price_eur: 10.0, tradable: true  },
    CommDef { id: 1, name: "Food",     init_price_eur: 12.0, tradable: true  },
    CommDef { id: 2, name: "Steel",    init_price_eur: 28.0, tradable: true  },
    CommDef { id: 3, name: "Goods",    init_price_eur: 32.0, tradable: true  },
    CommDef { id: 4, name: "Housing",  init_price_eur: 6.0,  tradable: false },
    CommDef { id: 5, name: "ManualW",  init_price_eur: 12.0, tradable: false },
    CommDef { id: 6, name: "SkilledW", init_price_eur: 18.0, tradable: false },
];

#[derive(Clone, Debug)]
pub struct Recipe {
    pub name: &'static str,
    pub out_comm: usize,
    pub out_qty: f64,
    pub in_raw: f64,
    pub in_steel: f64,
    pub in_manual: f64,
    pub in_skilled: f64,
    pub is_automated: bool,
    pub auto_upgrade_to: Option<usize>,
    pub retool_cost_eur: f64,
}

pub const RECIPES: [Recipe; 6] = [
    Recipe { name: "Mine",                     out_comm: comm::RAW_MAT, out_qty: 1.0, in_raw: 0.0,  in_steel: 0.0,  in_manual: 0.55, in_skilled: 0.08, is_automated: false, auto_upgrade_to: None,    retool_cost_eur: 0.0 },
    Recipe { name: "Farm",                     out_comm: comm::FOOD,    out_qty: 1.0, in_raw: 0.0,  in_steel: 0.0,  in_manual: 0.45, in_skilled: 0.05, is_automated: false, auto_upgrade_to: None,    retool_cost_eur: 0.0 },
    Recipe { name: "Steelworks (Manual)",      out_comm: comm::STEEL,   out_qty: 1.0, in_raw: 0.72, in_steel: 0.0,  in_manual: 0.35, in_skilled: 0.22, is_automated: false, auto_upgrade_to: Some(4), retool_cost_eur: 600.0 },
    Recipe { name: "Manufacturing (Manual)",   out_comm: comm::GOODS,   out_qty: 1.0, in_raw: 0.20, in_steel: 0.42, in_manual: 0.25, in_skilled: 0.38, is_automated: false, auto_upgrade_to: Some(5), retool_cost_eur: 850.0 },
    Recipe { name: "Steelworks (Auto)",        out_comm: comm::STEEL,   out_qty: 1.0, in_raw: 0.80, in_steel: 0.0,  in_manual: 0.14, in_skilled: 0.10, is_automated: true,  auto_upgrade_to: None,    retool_cost_eur: 0.0 },
    Recipe { name: "Manufacturing (Robotics)", out_comm: comm::GOODS,   out_qty: 1.0, in_raw: 0.22, in_steel: 0.48, in_manual: 0.10, in_skilled: 0.17, is_automated: true,  auto_upgrade_to: None,    retool_cost_eur: 0.0 },
];
