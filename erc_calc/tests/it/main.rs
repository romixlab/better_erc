//! The calculations on boards built in Rust code and on test schematics. `divider` is the one to copy.

mod circuit;
mod consumption;
mod dcdc;
mod decoupling;
mod divider;
mod filter;
mod gaps;
mod logic;
mod opamp;
mod passive;
mod resistance;
mod revision;
mod sag;
mod shunt;
mod zener;

use erc_calc::test_support::{Bench, Pin};

/// An INA181 at 3.3 V, with 500 kΩ from its − input to its output inside (SBOS793H section 7.4.5 p. 22)
fn sense_amplifier(bench: Bench, name: &str, [minus, out]: [&str; 2]) -> Bench {
    let pins = [
        Pin::output("1", "OUT", out),
        Pin::power("2", "GND", "GND"),
        Pin::input("3", "IN+", "/P"),
        Pin::input("4", "IN-", minus),
        Pin::power("5", "VS", "+3V3"),
        Pin::input("6", "REF", "GND"),
    ];
    bench.part(name, "Amplifier_Current:INA181", "INA181", &pins)
}
