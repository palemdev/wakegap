//! A few flights as CSV: one row for each second and aircraft.

use crate::approaches::{crosswind, seen, vectored};
use crate::scenario::RUNWAYS;
use crate::units::{DEGREE, FOOT, KNOT, MINUTE, SECOND};
use flight::{step, true_airspeed, Aircraft, Performance, Phase, Targets, Turn, HEAVY, LIGHT, MEDIUM, SUPER};
use math::{vec3, Vec3};
use std::fs::File;
use std::io::{self, BufWriter, Write};

pub fn write(path: &str) -> io::Result<()> {
    let mut out = BufWriter::new(File::create(path)?);
    writeln!(
        out,
        "flight,seconds,east_m,north_m,altitude_ft,ahead_nm,right_nm,heading_deg,airspeed_kt,ground_speed_kt,vertical_fpm,bank_deg,phase"
    )?;
    let runway = RUNWAYS[0];
    let calm = vec3(0.0, 0.0, 0.0);
    let (aircraft, targets) = vectored(&MEDIUM, runway, 1.0);
    fly(&mut out, "medium from the right", &MEDIUM, aircraft, targets, calm)?;
    let (aircraft, targets) = vectored(&HEAVY, runway, -1.0);
    fly(&mut out, "heavy in 20 kt from the left", &HEAVY, aircraft, targets, crosswind(&runway, 20.0))?;
    let (aircraft, targets) = vectored(&LIGHT, runway, 1.0);
    fly(&mut out, "light in 20 kt from the right", &LIGHT, aircraft, targets, crosswind(&runway, -20.0))?;
    let start = vec3(0.0, 0.0, 10_000.0 * FOOT);
    let speed = 250.0 * KNOT;
    let targets = Targets { heading: 270.0 * DEGREE, turn: Turn::Right, altitude: 1500.0, speed: 210.0 * KNOT, approach: None };
    let aircraft = Aircraft::new(start, 0.0, true_airspeed(speed, start.z));
    fly(&mut out, "super turns right and descends", &SUPER, aircraft, targets, calm)?;
    out.flush()
}

fn fly(
    out: &mut BufWriter<File>,
    name: &str,
    performance: &Performance,
    mut aircraft: Aircraft,
    targets: Targets,
    wind: Vec3,
) -> io::Result<()> {
    for tick in 0..15 * MINUTE {
        if tick % SECOND == 0 {
            let at = seen(aircraft.position, &RUNWAYS[0]);
            let velocity = aircraft.ground_velocity(wind);
            let phase = match aircraft.phase {
                Phase::Free => "free",
                Phase::Localiser(_) => "localiser",
                Phase::GlidePath(_) => "glide path",
                Phase::Flare(_) => "flare",
                Phase::Ground(_) => "ground",
                Phase::Holding(_) => "holding",
                Phase::LinedUp(_) => "lined up",
                Phase::Taxi(_) => "taxiing",
                Phase::TakeOff(_) => "take-off",
                Phase::ClimbOut(_) => "climb-out",
            };
            writeln!(
                out,
                "{name},{},{:.1},{:.1},{:.1},{:.4},{:.4},{:.2},{:.2},{:.2},{:.0},{:.2},{phase}",
                tick / SECOND,
                aircraft.position.x,
                aircraft.position.y,
                aircraft.position.z / FOOT,
                at.ahead,
                at.right,
                aircraft.heading / DEGREE,
                aircraft.airspeed / KNOT,
                (velocity.x * velocity.x + velocity.y * velocity.y).sqrt() / KNOT,
                aircraft.vertical_speed / FOOT * 60.0,
                aircraft.bank / DEGREE,
            )?;
        }
        step(&mut aircraft, performance, &targets, wind);
    }
    Ok(())
}
