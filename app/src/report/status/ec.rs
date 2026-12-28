//! The embedded controller: its two firmware copies and the hardware they run
//! on, when and why it last restarted, whether it recorded a crash, and the
//! power-offs it forced since.
//!
//! An EC restart and a forced power-off both take the host down, so nothing in
//! the log changes while this app runs, and the firmware changes only when
//! flashed: the page reads when shown, outside the feed.
//!
//! What each value is *called* is `frameguin_modelview::ec_firmware`'s and
//! `frameguin_modelview::ec_log`'s.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use adw::prelude::*;
use frameguin_contract as contract;
use frameguin_model::control::ec_firmware::EcFirmware;
use frameguin_model::control::ec_log::EcLog;
use frameguin_modelview::date::spelled;
use frameguin_modelview::ec_firmware;
use frameguin_modelview::ec_log::{
    NO_POWER_OFFS, UNAVAILABLE, crash_label, power_off_label, power_off_note, reset_label,
    running_for,
};
use frameguin_wire::Bus;
use gtk4::glib;

use super::{Section, Sidebar, Writes};
use crate::report::{value, value_row};

const TITLE: &str = "Embedded Controller";

pub(super) fn add(
    sidebar: &Rc<Sidebar>,
    section: Section,
    firmware: Option<&Rc<EcFirmware<Bus>>>,
    log: Option<&Rc<EcLog<Bus>>>,
    writes: &Rc<Writes>,
) {
    let page = adw::PreferencesPage::new();
    if let Some(control) = firmware {
        let shown = Rc::new(ShownFirmware::build(&page));
        let (control, writes) = (control.clone(), writes.clone());
        page.connect_map(move |_| {
            let (control, shown, writes) = (control.clone(), shown.clone(), writes.clone());
            glib::spawn_future_local(async move {
                let firmware = control.read().await.unwrap_or_else(|e| {
                    writes.toast_error("Reading the embedded controller's firmware", e);
                    // A flash may have replaced what an earlier read showed.
                    contract::EcFirmware::default()
                });
                shown.show(&firmware);
            });
        });
    }
    if let Some(control) = log {
        let shown = Rc::new(ShownLog::build(&page));
        let (control, writes) = (control.clone(), writes.clone());
        page.connect_map(move |_| {
            let (control, shown, writes) = (control.clone(), shown.clone(), writes.clone());
            glib::spawn_future_local(async move {
                match control.read().await {
                    Ok(log) => shown.show(&log),
                    Err(e) => {
                        shown.unread();
                        writes.toast_error("Reading the embedded controller's log", e);
                    }
                }
            });
        });
    }
    // After the handlers: the stack may map the page as it is added.
    sidebar.add(section, TITLE, &page);
}

struct ShownFirmware {
    group: adw::PreferencesGroup,
    rows: RefCell<Vec<adw::ActionRow>>,
}

impl ShownFirmware {
    fn build(page: &adw::PreferencesPage) -> Self {
        let group = adw::PreferencesGroup::builder().title("Firmware").build();
        page.add(&group);
        Self {
            group,
            rows: RefCell::default(),
        }
    }

    fn show(&self, firmware: &contract::EcFirmware) {
        for row in self.rows.take() {
            self.group.remove(&row);
        }
        let rows = ec_firmware::rows(firmware)
            .into_iter()
            .map(|shown| {
                let (row, value) = value_row(&self.group, shown.title);
                value.set_label(&shown.value);
                // The builder is whatever the build machine called itself.
                row.set_use_markup(false);
                row.set_subtitle(&shown.note.unwrap_or_default());
                row
            })
            .collect();
        self.rows.replace(rows);
    }
}

struct ShownLog {
    started_row: adw::ActionRow,
    started: gtk4::Label,
    reset: gtk4::Label,
    crash: gtk4::Label,
    power_offs: adw::PreferencesGroup,
    rows: RefCell<Vec<adw::ActionRow>>,
}

impl ShownLog {
    fn build(page: &adw::PreferencesPage) -> Self {
        let controller = adw::PreferencesGroup::new();
        let power_offs = adw::PreferencesGroup::builder()
            .title("Forced Power-Offs")
            .build();
        page.add(&controller);
        page.add(&power_offs);
        let (started_row, started) = value_row(&controller, "Running since");
        Self {
            started_row,
            started,
            reset: value(&controller, "Last restart"),
            crash: value(&controller, "Last crash"),
            power_offs,
            rows: RefCell::default(),
        }
    }

    fn show(&self, log: &contract::EcLog) {
        self.started.set_label(&local_time(log.started));
        self.started_row
            .set_subtitle(&running_for(log.started, unix_now()));
        self.reset.set_label(reset_label(log.reset));
        self.crash.set_label(crash_label(log.crashed));

        for row in self.rows.take() {
            self.power_offs.remove(&row);
        }
        let rows = if log.power_offs.is_empty() {
            vec![self.only_row(NO_POWER_OFFS)]
        } else {
            log.power_offs
                .iter()
                .map(|power_off| {
                    let (row, at) = value_row(&self.power_offs, power_off_label(power_off.cause));
                    row.set_subtitle(power_off_note(power_off.cause).unwrap_or_default());
                    at.set_label(&local_time(power_off.at));
                    row
                })
                .collect()
        };
        self.rows.replace(rows);
    }

    fn unread(&self) {
        // What an earlier read showed still holds.
        if !self.rows.borrow().is_empty() {
            return;
        }
        for label in [&self.started, &self.reset, &self.crash] {
            label.set_label(UNAVAILABLE);
        }
        self.rows.replace(vec![self.only_row(UNAVAILABLE)]);
    }

    fn only_row(&self, title: &str) -> adw::ActionRow {
        let row = adw::ActionRow::builder().title(title).build();
        self.power_offs.add(&row);
        row
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// `at` is in Unix seconds.
fn local_time(at: u64) -> String {
    i64::try_from(at)
        .ok()
        .and_then(|at| glib::DateTime::from_unix_local(at).ok())
        .and_then(|time| time.format("%Y-%m-%d %H:%M").ok())
        .map_or_else(|| "Unknown".to_owned(), |time| spelled(&time))
}
