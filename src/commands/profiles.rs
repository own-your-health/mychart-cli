//! `mychart profiles`: the logins this install signs in as. A profile is one
//! MyChart account at one organization. The commands are cli-common's, and
//! `migrate`, which moves what mychart 0.4 kept. A profile's patient contexts
//! are in its config settings; its sign-ins in the vault and its browser
//! profile go by its storage name.

use std::cell::Cell;

use pk_cli_auth::profile::{remove_vault_leftover, remove_with_browser, vault_leftovers};
use pk_cli_auth::vault::{KeyState, Migration};
use pk_cli_config::profile::command::{
    check_new_name, run_without_adopt, update_in, Change, DropEntry, ProfileHost,
    ProfilesWithoutAdopt,
};
use pk_cli_config::profile::leftovers::{Leftover, Leftovers, LeftoversArgs};
use pk_cli_config::profile::{ProfileName, Profiles, StoredProfile};
use pk_cli_core::{output, CliError};
use pk_med_smart::SessionStore;
use serde_json::{json, Value};

use super::{Ctx, BIN};
use crate::cli::ProfilesCmd;
use crate::config::Config;
use crate::session::{Context, Index, ProfileSettings};
use crate::vault::{count, lost_key, sweep};

pub fn run(ctx: &Ctx, cmd: &ProfilesCmd) -> Result<(), CliError> {
    match cmd {
        ProfilesCmd::Shared(ProfilesWithoutAdopt::List) if !ctx.json() => list(ctx),
        ProfilesCmd::Shared(cmd) => {
            if matches!(
                cmd,
                ProfilesWithoutAdopt::Remove { .. } | ProfilesWithoutAdopt::Leftovers(_)
            ) {
                ctx.note_vault();
            }
            run_without_adopt(cmd, &Host(ctx), &ctx.common)
        }
        ProfilesCmd::Migrate { name, org, patient } => migrate(ctx, name, org.as_deref(), patient),
    }
}

/// `profiles list` at a terminal; `--json` is the family's profile-list/v1.
fn list(ctx: &Ctx) -> Result<(), CliError> {
    let profiles = ctx.configured()?;
    if profiles.is_empty() {
        println!("No profiles: `{BIN} profiles add <NAME>`, one per MyChart account");
        return Ok(());
    }
    let mut rows = Vec::new();
    for name in profiles.names() {
        let settings: ProfileSettings = profiles.settings(name)?;
        let mut orgs: Vec<&str> = settings
            .contexts
            .iter()
            .map(|c| c.organization_name.as_str())
            .collect();
        orgs.dedup();
        rows.push(json!({
            "profile": name.as_str(),
            "patients": settings.contexts.len(),
            "organizations": orgs.join(", "),
        }));
    }
    output::table(&rows);
    Ok(())
}

/// What cli-common's `profiles` commands ask of mychart.
pub struct Host<'a>(pub &'a Ctx);

impl ProfileHost for Host<'_> {
    type Help = crate::cli::Help;
    fn bin(&self) -> &str {
        BIN
    }
    fn load(&self) -> Result<Profiles, CliError> {
        self.0.configured()
    }
    fn save(&self, profiles: &Profiles) -> Result<(), CliError> {
        self.update(&mut |now| {
            *now = profiles.clone();
            Ok(())
        })
    }
    fn update(&self, change: Change<'_>) -> Result<(), CliError> {
        update_in(&self.0.store, |c: &mut Config| &mut c.profiles, change)
    }

    /// Whatever can refuse does so first, with everything in place: a move that
    /// has to be finished, the keychain, and a Chrome open on the browser profile.
    /// The sign-ins its settings list go by their names, which needs no key, and
    /// any other of the profile when the key is at hand without a dialog. Settings
    /// that do not read name no sign-in: then the key is needed.
    fn remove_data(&self, gone: &StoredProfile, drop_entry: DropEntry<'_>) -> Result<(), CliError> {
        let ctx = self.0;
        if ctx.current(gone).is_ok() {
            if let Some(row) = half_moved(ctx, gone, &ctx.legacy_index()?.load()?)? {
                return Err(finish_move_first(gone.name(), &row));
            }
        }
        let check = || match ctx.current(gone) {
            Ok(_) => ctx.vault.reachable(),
            Err(_) => read_key(ctx),
        };
        let swept = Cell::new(true);
        let delete = || match ctx.current(gone) {
            // Another removal took the profile, and its sign-ins with it.
            Ok(None) => Ok(()),
            Ok(Some((_, s))) => {
                let sessions = ctx.sessions(gone);
                for c in &s.contexts {
                    sessions.delete(&c.account())?;
                }
                swept.set(sweep(&ctx.vault, gone)?);
                Ok(())
            }
            Err(_) => ctx.vault.remove_owned(gone).map(drop).map_err(lost_key),
        };
        remove_with_browser(
            &ctx.lock,
            gone,
            check,
            &ctx.browser_profiles.forget,
            delete,
            drop_entry,
        )?;
        if !swept.get() && count(&ctx.vault) > 0 {
            ctx.note(format!(
                "Only the sign-ins the profile lists were looked for: `{BIN} profiles leftovers` \
                 lists any other kept under `{}`",
                gone.storage()
            ));
        }
        Ok(())
    }

    fn leftovers(&self, args: &LeftoversArgs, found: &mut Leftovers) -> Result<(), CliError> {
        vault_leftovers(&self.0.vault, args, &[], found).map_err(lost_key)?;
        for storage in (self.0.browser_profiles.kept)()? {
            found.browser_profile(storage);
        }
        Ok(())
    }

    /// The steps that can refuse come first, with everything then left in
    /// place: the keychain, then the browser profile (a Chrome open on it).
    fn remove_leftover(&self, left: &Leftover) -> Result<(), CliError> {
        let ctx = self.0;
        if left.entries > 0 {
            read_key(ctx)?;
        }
        (ctx.browser_profiles.forget)(&left.storage_name)?;
        let removed = ctx.lock.forget(|| remove_vault_leftover(&ctx.vault, left));
        removed.map(drop).map_err(lost_key)
    }
}

/// The vault's key, which what is asked next needs: lost or not given, nothing
/// changes.
fn read_key(ctx: &Ctx) -> Result<(), CliError> {
    match ctx.vault.read_key()? {
        KeyState::Lost(e) => Err(lost_key(e)),
        KeyState::NoEntries | KeyState::Read => Ok(()),
    }
}

/// The row of `rows`, which mychart 0.4 left in `contexts.json`, whose move
/// into `profile` stopped partway: the vault has its sign-in there and the
/// profile's settings do not list it. Reads no key.
fn half_moved(
    ctx: &Ctx,
    profile: &StoredProfile,
    rows: &[Context],
) -> Result<Option<Context>, CliError> {
    let settings = ctx.current(profile)?.map(|(_, s)| s).unwrap_or_default();
    let sessions = ctx.sessions(profile);
    for row in rows {
        let listed = settings
            .contexts
            .iter()
            .any(|c| c.account() == row.account());
        if !listed && sessions.contains(&row.account())? {
            return Ok(Some(row.clone()));
        }
    }
    Ok(None)
}

/// The refusal while a move into `profile` is unfinished: the vault may hold
/// the only copy of that sign-in.
fn finish_move_first(profile: &ProfileName, row: &Context) -> CliError {
    CliError::Usage(format!(
        "moving the sign-in of patient {} at {} into profile `{profile}` stopped partway, and has \
         to finish first",
        row.display(),
        row.organization_name
    ))
    .with_remedy(format!(
        "finish it with `{BIN} profiles migrate {profile} --org {} --patient {}`",
        row.organization, row.id
    ))
}

/// One login's sign-ins from mychart 0.4 (a Keychain item each, listed in
/// `contexts.json`) into `name`, through pk-med-smart's `migrate_sessions`:
/// no network, no new approval in MyChart. `--org` and `--patient` choose the
/// rows; rows that span more than one login (organization and signed-in user)
/// are refused, since a profile is one login. The rows not chosen stay in
/// `contexts.json` for another profile's migration. One-way: mychart 0.4
/// finds neither the items nor the rows that moved.
///
/// The order is what lets it stop anywhere and be run again: the profile is
/// added, then for each sign-in its copy is stored and the old item deleted,
/// the profile's settings list it, and its row leaves `contexts.json`. Until
/// that last write the same command finds the row and finishes
/// ([`half_moved`]).
fn migrate(ctx: &Ctx, name: &str, org: Option<&str>, patients: &[String]) -> Result<(), CliError> {
    let name = ProfileName::parse(name)?;
    let host = Host(ctx);
    let profiles = ctx.configured()?;
    check_new_name(&host, &profiles, &name)?;
    let index = ctx.legacy_index()?;
    let rows = index.load()?;
    let wanted = |c: &Context| {
        org.is_none_or(|o| c.organization == o || c.organization_name.eq_ignore_ascii_case(o))
            && (patients.is_empty()
                || patients
                    .iter()
                    .any(|p| c.id == *p || c.label.as_deref() == Some(p.as_str())))
    };
    let chosen: Vec<Context> = rows.into_iter().filter(wanted).collect();
    if let Some(p) = patients.iter().find(|p| {
        !chosen
            .iter()
            .any(|c| c.id == **p || c.label.as_deref() == Some(p.as_str()))
    }) {
        return Err(CliError::NotFound(format!(
            "no sign-in mychart 0.4 kept is patient `{p}`{}",
            org.map(|o| format!(" at {o}")).unwrap_or_default()
        )));
    }
    if chosen.is_empty() && org.is_some() {
        return Err(CliError::NotFound(format!(
            "no sign-in mychart 0.4 kept is at {}",
            org.unwrap_or_default()
        )));
    }
    let logins = logins(&chosen);
    if logins.len() > 1 {
        return Err(CliError::Usage(format!(
            "mychart 0.4 kept {} logins' sign-ins and a profile holds one: {}",
            logins.len(),
            logins.join("; ")
        ))
        .with_remedy(format!(
            "move one login per profile: `{BIN} profiles migrate <NAME> --org <ORG> [--patient \
             <WHO>]`"
        )));
    }
    for other in profiles.names().filter(|other| **other != name) {
        let other = profiles.stored(other)?;
        if let Some(row) = half_moved(ctx, &other, &chosen)? {
            return Err(finish_move_first(other.name(), &row));
        }
    }
    ctx.note_vault();
    let mut added = false;
    host.update(&mut |profiles| {
        check_new_name(&host, profiles, &name)?;
        added = profiles.add(name.clone());
        Ok(())
    })?;
    let profile = ctx.configured()?.stored(&name)?;
    let sessions = ctx.sessions(&profile);
    let mut done = Migration::default();
    let mut contexts = 0;
    for row in chosen {
        let account = row.account();
        // One account per call, so each sign-in is listed as soon as it moved.
        let one = pk_med_smart::migrate_sessions(
            &*ctx.legacy,
            &sessions.shared(),
            std::slice::from_ref(&account),
            &ctx.lock,
        )
        .map_err(lost_key)?;
        done.moved += one.moved;
        done.kept += one.kept;
        done.absent += one.absent;
        // Moved, or there already; a row whose sign-in is neither has nothing
        // left to sign in with.
        if sessions.contains(&account)? {
            contexts += 1;
            ctx.update_settings(&profile, |settings| {
                // The profile's own sign-in was the newer one: its row stays.
                let listed = settings.contexts.iter().any(|c| c.account() == account);
                if one.moved > 0 || !listed {
                    settings.upsert(row.clone());
                }
            })?;
        }
        ctx.lock.hold(|| index.remove(&row.organization, &row.id))?;
    }
    let left = index.load()?.len();
    if left == 0 {
        remove_index(&index)?;
    }
    output::emit(
        ctx.json(),
        "profile-migrate",
        json!({
            "profile": name.as_str(),
            "profile_added": added,
            "moved": done.moved,
            "kept": done.kept,
            "absent": done.absent,
            "contexts": contexts,
            "left": left,
        }),
        |_: &Value| {
            println!(
                "Profile {name}: {} sign-in{} moved, {} already there, {} not found; {} patient \
                 context{} in the profile; mychart 0.4 no longer finds them",
                done.moved,
                if done.moved == 1 { "" } else { "s" },
                done.kept,
                done.absent,
                contexts,
                if contexts == 1 { "" } else { "s" },
            );
            if left > 0 {
                println!(
                    "{left} of mychart 0.4's sign-ins are another login's and stay for its \
                     profile: `{BIN} profiles migrate <NAME> --org <ORG>`"
                );
            }
        },
    );
    Ok(())
}

/// The last row left it: the file goes.
fn remove_index(index: &Index) -> Result<(), CliError> {
    match std::fs::remove_file(index.path()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(CliError::Other(format!(
            "removing {}: {e}",
            index.path().display()
        ))),
    }
}

/// Each login among `rows`, described: its organization and the patients
/// it signed in. A login is an organization and the user who signed in
/// (`fhirUser`), so a parent's own row and a child's row through proxy
/// access are one.
fn logins(rows: &[Context]) -> Vec<String> {
    let mut seen: Vec<(&str, Option<&str>, String, Vec<String>)> = Vec::new();
    for c in rows {
        let key = (c.organization.as_str(), c.fhir_user.as_deref());
        match seen.iter_mut().find(|(o, u, ..)| (*o, *u) == key) {
            Some((.., who)) => who.push(c.display()),
            None => seen.push((
                key.0,
                key.1,
                format!("{} ({})", c.organization_name, c.organization),
                vec![c.display()],
            )),
        }
    }
    seen.into_iter()
        .map(|(_, _, org, who)| format!("{org}: {}", who.join(", ")))
        .collect()
}
