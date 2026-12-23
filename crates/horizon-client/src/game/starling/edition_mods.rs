//! Horizon PE: the rows and pages in Options > Mods of the three mods this edition's own source
//! holds (cinematic.rs, falling_trees.rs place_pop): Cinematic Interactions, AFK Cinematics and
//! A Good Place. Their bundles in native-mods/ only bring them here, so each is listed, turned
//! off and set up as any other mod is.
// Only the bundles call the rows and pages: a build without them has neither.
#![allow(dead_code)]
use super::Game;
use crate::game::native_hooks::NativeMod;
use std::sync::atomic::{AtomicU32, Ordering};

pub(in crate::game) const STATIONS: &str = "cinematic_interactions";
pub(in crate::game) const AFK: &str = "afk_cinematics";
pub(in crate::game) const PLACE: &str = "a_good_place";

/// The seconds without a touch before the filming, and the sizes of a placed block's landing.
const WAITS: [u32; 4] = [15, 30, 60, 120];
const SIZES: u32 = 3;
/// Not read from the mod's settings yet.
const UNREAD: u32 = u32::MAX;
static WAIT: AtomicU32 = AtomicU32::new(UNREAD);
static SIZE: AtomicU32 = AtomicU32::new(UNREAD);

fn thai() -> bool {
    horizon_client::lang::code()
        .to_ascii_lowercase()
        .starts_with("th")
}

fn either(th: &'static str, en: &'static str) -> &'static str {
    if thai() { th } else { en }
}

fn switch(on: bool) -> &'static str {
    if on {
        either("เปิด", "ON")
    } else {
        either("ปิด", "OFF")
    }
}

/// The row of mod id.
pub(in crate::game) fn row(id: &str) -> Option<NativeMod> {
    let (title, description) = match id {
        STATIONS => (
            "Cinematic Interactions 1.1.0",
            either(
                "กล้องเคลื่อนเข้าไปหาโต๊ะคราฟต์ เตาเผา ทั่ง โต๊ะเอนแชนต์ และโต๊ะอื่น ๆ ตอนใช้งาน โต๊ะคราฟต์กับเตาเผาวางของบนตัวบล็อกด้วยมือได้",
                "The camera leans into a crafting table, furnace, anvil, enchanting table or other workstation you use; at a crafting table and a furnace the items are laid on the block by hand.",
            ),
        ),
        AFK => (
            "AFK Cinematics 1.1.0",
            either(
                "ไม่แตะจอสักพัก กล้องจะถ่ายตัวละครจากหลายมุมแบบภาพยนตร์ แตะจอเพื่อเล่นต่อ",
                "Leave the screen alone for a while and the camera films you from different angles. Touch anything to play on.",
            ),
        ),
        PLACE => (
            "A Good Place 1.1.0",
            either(
                "บล็อกที่วางจะลอยมาจากมือแล้วเด้งลงตำแหน่ง",
                "A block you place comes from your hand and lands in its place with a pop.",
            ),
        ),
        _ => return None,
    };
    Some(NativeMod {
        id: id.into(),
        title: title.into(),
        description: description.into(),
        keys: Vec::new(),
    })
}

impl Game<'_> {
    fn edition_number(&self, kept: &AtomicU32, id: &str, key: &str, usual: u32) -> u32 {
        let had = kept.load(Ordering::Relaxed);
        if had != UNREAD {
            return had;
        }
        let read = self
            .native_setting(id, key)
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(usual);
        kept.store(read, Ordering::Relaxed);
        read
    }

    /// How long nothing is touched before the filming starts, in seconds.
    pub(in crate::game) fn afk_wait(&self) -> u32 {
        self.edition_number(&WAIT, AFK, "wait", 30).clamp(5, 600)
    }

    /// How far a placed block lands from: 0 a little to 2 a lot.
    pub(in crate::game) fn place_pop_size(&self) -> u32 {
        self.edition_number(&SIZE, PLACE, "size", 1).min(SIZES - 1)
    }

    /// The buttons of mod id's page.
    pub(in crate::game) fn edition_mod_page(&self, id: &str, buttons: &mut Vec<String>) {
        let extras = &self.settings.extras;
        match id {
            STATIONS => {
                buttons.push(format!(
                    "{}: {}",
                    either("ซูมเข้าโต๊ะ", "Lean into workstations"),
                    switch(extras.cinematic_stations)
                ));
                buttons.push(format!(
                    "{}: {}",
                    either("วางของด้วยมือ", "Lay items by hand"),
                    switch(extras.hands_on_stations)
                ));
            }
            AFK => buttons.push(format!(
                "{}: {} {}",
                either("เริ่มถ่ายหลังไม่แตะจอ", "Starts after"),
                self.afk_wait(),
                either("วินาที", "seconds")
            )),
            PLACE => buttons.push(format!(
                "{}: {}",
                either("ความแรง", "Strength"),
                match self.place_pop_size() {
                    0 => either("เบา", "Soft"),
                    1 => either("ปกติ", "Normal"),
                    _ => either("แรง", "Strong"),
                }
            )),
            _ => {}
        }
    }

    /// Button of mod id's page was pressed.
    pub(in crate::game) fn edition_mod_click(&mut self, id: &str, button: usize) {
        match (id, button) {
            (STATIONS, 0 | 1) => {
                let extras = &mut self.settings.extras;
                let flag = if button == 0 {
                    &mut extras.cinematic_stations
                } else {
                    &mut extras.hands_on_stations
                };
                *flag = !*flag;
                self.settings.save(&Self::options_path());
            }
            (AFK, 0) => {
                let now = self.afk_wait();
                let next = WAITS.into_iter().find(|w| *w > now).unwrap_or(WAITS[0]);
                WAIT.store(next, Ordering::Relaxed);
                self.native_set_setting(AFK, "wait", &next.to_string());
            }
            (PLACE, 0) => {
                let next = (self.place_pop_size() + 1) % SIZES;
                SIZE.store(next, Ordering::Relaxed);
                self.native_set_setting(PLACE, "size", &next.to_string());
            }
            _ => {}
        }
    }
}
