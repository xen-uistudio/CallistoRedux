//! Was in der Mission zu tun ist. Das Spiel führt je Ziel einen Text und ein Bit für verfügbar,
//! erledigt und verfehlt; sein Missionsskript sagt, auf welchen Akteur welches Ereignis wartet.

use crate::{mem::*, native::*, *};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Duty { Scan, Destroy, Protect }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State { Open, Done, Failed }

pub struct Goal { pub text: String, pub state: State, pub since: f64, pub main: bool }

#[derive(Default)]
pub struct Tasks {
    script: usize,
    at: f64,
    pub goals: Vec<(usize, Goal)>,
    /// Was mit einem Akteur noch zu tun ist, und mit welchen schon alles getan ist.
    pub duty: HashMap<usize, Duty>,
    pub done: HashSet<usize>,
    /// Ereignisse, die schon scharf waren.
    armed: HashSet<usize>,
}

// Auslöser und Aktionen im Missionsskript
const IDENTIFY: u8 = 6;
const WRECKED: u8 = 8;
const DESTROYED: u8 = 10;
const NOT_EXISTS: u8 = 19;
const FAIL: u16 = 0xb;
const ACTIVE: u8 = 1;

/// Das Skript und seine Akteure liegen in einem Block.
fn near(script: usize, p: usize) -> bool { p >= script.saturating_sub(0x1000) && p < script + 0x80000 && p % 2 == 0 }

/// Der Akteur, oder bei einer Gruppe alle.
unsafe fn members(script: usize, p: usize) -> Vec<usize> {
    if !near(script, p) { return vec![]; }
    if rd::<i32>(p + 4) != -1 { return vec![p]; }
    (0..5).map(|i| rd(p + 8 + i * 4)).filter(|&q| near(script, q)).collect()
}

impl Tasks {
    /// `sides`: Akteur und Seite aller Gegenstände auf dem Radar.
    pub unsafe fn refresh(&mut self, sides: &HashMap<usize, (u32, bool)>, now: f64) {
        let script: usize = rd(at::SCRIPT());
        if script != self.script || now < self.at { *self = Tasks { script, ..Default::default() }; }
        if script < 0x10000 || now - self.at < 0.15 { return; }
        self.at = now;
        self.goals(now);

        let mut duty = HashMap::new();
        let mut done = HashSet::new();
        let table: usize = rd(script + 16);
        for i in 0..rd::<u16>(script + 4) as usize {
            if !near(script, table) { break; }
            let e: usize = rd(table + i * 4);
            if !near(script, e) { continue; }
            let (state, kind): (u8, u8) = (rd(e + 1), rd(e + 2));
            if state != ACTIVE && kind != IDENTIFY { continue; }
            if !matches!(kind, IDENTIFY | WRECKED | DESTROYED | NOT_EXISTS) { continue; }
            let args: usize = rd(e + 4);
            if !near(script, args) { continue; }
            if kind == IDENTIFY {
                // Oft schaltet das Skript den Auslöser erst in der Nähe scharf; zu scannen ist es trotzdem.
                // War er schon scharf und ist es nicht mehr, ist die Sache erledigt.
                if state == ACTIVE { self.armed.insert(e); }
                let waits = state == ACTIVE || state == 0 && !self.armed.contains(&e);
                let here: Vec<_> = members(script, rd(args)).into_iter().filter_map(|a| sides.get(&a).map(|s| (a, s.0, s.1))).filter(|a| a.1 != 0).collect();
                let again = state == ACTIVE && here.iter().all(|a| a.2);
                for (a, _, scanned) in here { if waits && (!scanned || again) { duty.insert(a, Duty::Scan); } else { done.insert(a); } }
                continue;
            }
            for a in members(script, rd(args)) {
                let Some(&(side, _)) = sides.get(&a) else { continue };
                let actions: usize = rd(e + 8);
                let fails = near(script, actions) && (0..rd::<u8>(e + 3) as usize).any(|k| { let x: usize = rd(actions + k * 4); near(script, x) && rd::<u16>(x) == FAIL });
                if fails { duty.entry(a).or_insert(Duty::Protect); } else if matches!(side, 1 | 2) { duty.entry(a).or_insert(Duty::Destroy); }
            }
        }
        done.retain(|a| !duty.contains_key(a));
        self.done = done;
        self.duty = duty;
    }

    unsafe fn goals(&mut self, now: f64) {
        let (all, open, done, failed): (u32, u32, u32, u32) = (rd(at::GOALS()), rd(at::GOALS_OPEN()), rd(at::GOALS_DONE()), rd(at::GOALS_FAILED()));
        let handle: usize = rd(at::MISSION());
        let mut data = 0;
        let mut locked = false;
        for i in 0..32usize {
            if (all & open | done | failed) >> i & 1 == 0 { continue; }
            let state = if failed >> i & 1 != 0 { State::Failed } else if done >> i & 1 != 0 { State::Done } else { State::Open };
            if let Some((_, g)) = self.goals.iter_mut().find(|g| g.0 == i) {
                if g.state != state { (g.state, g.since) = (state, now); }
                continue;
            }
            if handle < 0x10000 { break; }
            if data == 0 {
                data = rd(handle);
                // die unteren Bits sagen, dass die Daten gerade ausgelagert sind
                if data & 3 != 0 { data = gp_call(at::LOCK(), handle, 0, 0, 0); locked = true; }
            }
            if data < 0x10000 { break; }
            let texts: usize = rd(data);
            let t: usize = if texts < 0x10000 { 0 } else { rd(texts + i * 4) };
            if t < 0x10000 { continue; }
            self.goals.push((i, Goal { text: text(t as *const u8), state, since: now, main: i < 16 }));
        }
        if locked && data != 0 { gp_call(at::UNLOCK(), handle, 0, 0, 0); }
        self.goals.sort_by_key(|g| g.0);
    }

    pub fn next(&self) -> Option<usize> { self.goals.iter().position(|g| g.1.state == State::Open) }
}
