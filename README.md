# mychart

Pull your own health records, and your children's through MyChart proxy
access, from any health system that runs Epic, through Epic's
patient-access SMART on FHIR API.

It is for anyone with a MyChart account: a patient, or a parent or
caregiver with proxy access. It runs on your own computer (macOS; Linux
builds too), and you register your own free app with Epic once, so no
company or server stands between you and your health system.

Unofficial; not affiliated with or endorsed by Epic Systems Corporation.
MyChart is Epic's trademark.

## Quick start

1. **Install** mychart ([Install](#install)) and, to file the records,
   [medrec](https://github.com/own-your-health/medrec-cli).
2. **Register your app with Epic, once.** It is free and takes about 20
   minutes at [fhir.epic.com](https://fhir.epic.com), then a wait of a few
   hours for Epic to sync it. `mychart registration` prints every field
   and the value to enter; [docs/registration.md](docs/registration.md)
   walks through it step by step. Store what Epic gives you:

   ```sh
   mychart config set sandbox_client_id <Non-Production Client ID>
   mychart config set client_id <Client ID>
   mychart config set redirect_uri https://piekstra.github.io/mychart-cli/callback
   ```

3. **Find your health system** and check that it knows your app:

   ```sh
   mychart orgs search "<health system>"       # Epic's directory, cached weekly
   mychart auth probe --org <ID>               # `known`: you can sign in
   ```

4. **Sign in**, one profile per MyChart account at an organization:

   ```sh
   mychart profiles add <NAME>
   mychart auth login --profile <NAME> --org <ID> --label <WHO>
   ```

   A Chrome window opens at your health system's MyChart. Sign in, pick
   the person if MyChart lists several, and when it asks how long to
   share, choose the longest period.
5. **Export into medrec**, which runs mychart's export itself:

   ```sh
   medrec --profile <FOLDER> import --from mychart --from-profile <NAME> --org <ID> --patient <WHO>
   ```

Other reads: `mychart patients list`, `mychart documents list|download`,
`mychart api GET Patient/<id>`, and `mychart records export --ndjson`, the
`records-stream/v1` stream medrec reads. Every command that uses a sign-in
takes `--profile <NAME>`.

**What needs you.** Registering the app at fhir.epic.com (an account, an
emailed confirmation, the form). Each sign-in: MyChart's user id,
password and any code it sends, the choice of patient, and the approval to
share. And once per newly installed or upgraded mychart, the macOS dialog
asking to use its Keychain key: choose **Always Allow**.

**How long a sign-in lasts.** For the period you choose in MyChart, from
the organization's options (1 hour to 1 year on Epic's screens). Until it
ends, mychart renews access by itself, without a browser; after, `mychart
auth login` again. Removing the app under MyChart's linked apps, or
`mychart auth logout`, ends it sooner.

`mychart` only reads. Records go where you send them; nothing is sent
anywhere else.

## What this app does with your records

`mychart` runs on your own computer. There is no mychart server, account
or company between you and your health system: each person or household
registers its own copy of the app with Epic.

- **What it reads.** The records your health system lets your MyChart
  account share with apps, over Epic's patient-access FHIR API: allergies,
  conditions, medications, immunizations, lab results and vital signs,
  procedures, encounters, care plans and goals, clinical notes, and the
  reports and scanned documents attached to them. For a child, only what
  your proxy access in MyChart allows. MyChart may let you choose what to
  share when you sign in.
- **What it changes.** Nothing. It never writes to your health system.
- **Where records go.** To the computer it runs on: printed to its output
  or saved to a file or folder you name. It sends them to no other server,
  sells and shares nothing, and has no analytics or tracking.
- **What it keeps.** Your sign-ins (access tokens and a key made on your
  computer), encrypted under `~/.config/mychart/vault/` with one key in the
  macOS Keychain; your profiles and who each one signed in (patient ids and
  labels, no record contents) in `~/.config/mychart/config.json`; and each
  profile's Chrome profile, which keeps your health system's sign-in
  cookies.
- **Ending access.** `mychart auth logout` deletes the stored sign-in.
  MyChart's "Manage My Linked Apps and Devices" ends the app's access at
  your health system. Access also ends on its own after the period you
  chose in MyChart.

The source code is public in this repository, and anyone can read what it
does.

## Install

```sh
curl -sSL https://github.com/own-your-health/mychart-cli/releases/latest/download/mychart-aarch64-apple-darwin.tar.gz | tar xz
mv mychart ~/.local/bin/        # or anywhere on PATH
mychart self-update             # later releases
```

Release assets: `mychart-<target>.tar.gz` and `.sha256` for
`aarch64-apple-darwin`, `x86_64-apple-darwin` and
`x86_64-unknown-linux-gnu`. From source: `make install`.

## Commands

| Command | What it does |
|---|---|
| `orgs refresh\|list\|search` | Epic's directory of organizations (`org-list/v1`), downloaded at most weekly into `~/.cache/mychart` |
| `profiles list\|add\|rename\|remove\|leftovers\|migrate` | The logins this install signs in as, one per MyChart account at an organization, and what is kept that no profile has (`profile-list/v1`, `profile-change/v1`, `profile-leftovers/v1`, `profile-leftover-removed/v1`); `migrate [--org <ORG>] [--patient <WHO>]` moves one login's sign-ins from mychart 0.4 into one, for good |
| `auth login --org <ORG> [--label <WHO>]` | Standalone patient launch in the profile's Chrome window (PKCE), then Epic's dynamic client registration so access lasts for the period chosen in MyChart |
| `auth status` / `auth logout [--forget]` / `auth reset` | Each of the profile's sign-ins and its state (`auth-status/v1`), and whether this install has its client ids (`clients`); remove one or all, and with `--forget` the settings other than profiles; `reset` removes every sign-in and the vault's key, for every `--config`, with what mychart 0.4 kept and this config lists, and asks first (`auth-reset/v1`, the family's: `entries_removed`, and `sessions_removed`, the same count, deprecated: it goes at the next minor version; its `remedy` names `mychart auth login --profile <NAME> --org <ORG>` for each profile of this config that listed patients). Each row of `auth status` has `status.stored`: `true` when a sign-in is stored for the patient, one that does not read included, and `false` for a listed patient with none, as after an interrupted sign-in or a reset. When the config does not read, the reset's `remedy` says that who signs in again is not known, and why |
| `auth key [--no-dialog] [--wait <SECONDS>]` | Asks the keychain for the vault's key and says what it did (`auth-key/v1`). Run it first after an install, at the screen |
| `auth probe --org <ORG>` | Whether the organization knows this app's client id and redirect, without signing in (`auth-probe/v1`) |
| `patients list [--status]` | The patients signed in, each with `self` or `proxy` (`patient-list/v1`) |
| `records export --patient <ID> [--since D] --ndjson` | Every resource the organization serves, documents included, as `records-stream/v1` |
| `records export --patient <ID> -o <DIR>` | The same stream into `<DIR>/records.ndjson`, for Epic's sandbox and test servers only (`records-export/v1`); one cut short goes to `records.incomplete.ndjson` |
| `documents list\|download` | Notes, reports and scans (`documents/v1`) |
| `api GET <path>` | One FHIR read as the signed-in patient |
| `registration` | What to enter in Epic's developer portal: every field of its pages, the redirect URIs for this install's port, the 165 APIs to select, and the commands that store the two client ids (`registration/v2`). Reads no secret and makes no request |
| `config path\|show\|set\|unset` | Client ids, redirect port and https redirect page, scope, directory URL; `show` lists profiles by name and patient count only |
| `info` | Family standard (`cli-info/v1`), plus `clients`: whether the production and sandbox client ids are set, with at most their last four characters |
| `completions`, `self-update` | Family standard |

Every command takes `--json`. Every command that uses a sign-in (`auth
login|status|logout`, `patients`, `records`, `documents`, `api`) takes
`--profile <NAME>`; there is no default, and no variable or setting picks one,
so one login's command never runs as another's. The other commands refuse it.

| Exit code | When |
| --- | --- |
| 0 | ok |
| 1 | other errors. From the keychain, for every command but `auth key`: the vault's key is lost (`mychart auth reset`), or it was not given at a terminal: its dialog was denied there, or the keychain is locked; nothing is lost, so run the command again and allow it. While the dialog is open the command waits |
| 2 | usage |
| 3 | no sign-in is stored, the organization ended it, or what is stored does not read. `error.remedy` has the command. Also the vault's key not given with nobody to answer: a read without a terminal that waited 60 seconds for its dialog (`MYCHART_KEYCHAIN_WAIT` sets another wait in seconds, `0` for none; do not run it again at once, since each run raises another dialog: answer it, or run `mychart auth key` at the screen), `profiles leftovers` with `--no-dialog` or `--wait`, and `auth key` whenever it did not get the key (a denied dialog, `--no-dialog` when one is needed, `--wait` ran out) |
| 4 | not found |
| 5 | the organization or the network failed; the keychain is out of reach (`error.reason` is `keychain_unreachable`: the process outlived its login session, or runs with another HOME); or another mychart held the lock on the stored sign-ins for too long. After that last one `auth logout` has deleted the sign-ins: run it again to finish |
| 6 | a command that asks first (`auth reset`, `profiles remove`, `profiles leftovers --remove`) without a terminal to ask on and without `--force` |

A key that was not given has `error.reason` `key_not_read`, whatever the exit
code: exit 1 at a terminal, exit 3 without one past its wait, and exit 3 from
`auth key` always (cli-common's `auth key` contract, DESIGN.md §1.4). A script
that must tell "allow the keychain's dialog" from "sign in again" reads
`error.reason`.

`records export --ndjson` that fails before its stream begins prints the error
line, then its `--json` error document as the last line of stderr, so medrec
reads why; stdout stays empty. `--ndjson` with `--json` is refused (exit 2),
with its document on stdout as `--json` asks, since no stream begins.

## Profiles

What mychart keeps for a profile is its sign-ins, the vault entries `<storage
name>/<organization>/<patient>`, and its Chrome profile.

A storage name is a profile's own and never changes: the name the profile was
added with, or for one added since `profiles rename` came, that name and 16
random hex digits (`storage_name` in the config). So a rename keeps the sign-ins,
and a profile removed and added again, or a config made anew, starts signed out.

`profiles leftovers` lists what is kept that no profile in this config has, and
`--remove <STORAGE_NAME>` deletes one after asking. Another `--config` of yours
may still use a listed one. `profiles remove` takes the sign-ins the profile lists,
and any other of its own when the vault reads without a dialog; when it does not,
the command says to look at `profiles leftovers`.

`medrec refresh` finds a source's login by the profile's name. After a rename,
bind the source again: `medrec --profile <FOLDER> refresh add --source <ID>
--provider-profile <NEW NAME>`.

### Upgrading

To v0.9.0 (cli-common v0.57.0, medical-common v0.6.21), nothing to do for
sign-ins. Scripts change where they relied on one of these:

- `auth-reset/v1` counts what went as `entries_removed`, with
  `ended_at_provider: false` and a `remedy` naming the profiles to sign in again.
  `sessions_removed`, the same count, is still there and deprecated: it goes at
  the next minor version.
- `auth status` has `status.stored` on every row: `false` for a patient listed
  with no stored sign-in, `true` otherwise.
- A command that nobody watches no longer waits for ever for the keychain:
  without a terminal it ends after 60 seconds with exit 3 (`key_not_read`).
- A missing, unknown or malformed `--profile` has a reason in the JSON error:
  `profile_required`, `profile_unknown`, `profile_invalid`. Exit 2, as before.
- `records export --ndjson` without `--json` that fails before its stream begins
  ends stderr with its error document.

Going back: the first `profiles add`, `rename` or `migrate` of this release
keeps the config as it was, in `config.json.before-storage-names`. To return to
v0.8.0, install it and put that file in the place of `config.json`. Profiles
added since are not in it.

From earlier versions, nothing to do for sign-ins: the profiles you have keep their names, sign-ins and
settings. Scripts change where they relied on one of these:

- `MYCHART_PROFILE` is not read. Pass `--profile`.
- A command that uses no sign-in refuses `--profile` (exit 2). It ignored it.
- `profiles add` and `profiles remove` print `profile-change/v1`.
- `profiles add` of a configured profile is exit 2 (it was 0), and `profiles
  remove` of one that is not is exit 2 (it was 4). A setup step that may run
  twice checks `profiles list --json` first.
- A keychain that is out of reach (the process outlived its login session, or
  runs with another HOME) is exit 5 (it was 1), with `error.reason`
  `keychain_unreachable`. A vault key that was not given is exit 1 as before, now
  with `error.reason` `key_not_read`.
- `auth login` asks the keychain before the window opens.
- `records export` ends incomplete and `documents download --all` stops, both
  with exit 5, when the token cannot be renewed partway for another reason than a
  refusal (a server error, no connection). They skipped what was left and were
  exit 0.
- `mychart --version` adds the commit and the build time after the number. `mychart
  -V` prints the number alone.
- A sign-in that a newer mychart stored has no `error.reason` any more (it was
  `credential_unreadable`): it is not damaged. The exit code stays 3.

Going back to v0.7.1 works until a profile is added or renamed. After that v0.7.1
refuses the config (exit 1, "was written by a newer version") and changes
nothing. Before going back, remove each profile added since and rename each
renamed one back, with this release. A profile removed for this is added and
signed in again there.

## How sign-in works

1. `mychart` reads the organization's endpoints from its FHIR server and
   opens its MyChart sign-in page in a Chrome window of the profile's own,
   so one login's cookies never sign in another. A parent with proxy
   access picks the child there; each person is one sign-in. Without
   Chrome it falls back to the default browser, whose cookies every
   profile shares.
2. MyChart redirects to `http://127.0.0.1:7468/callback`, where `mychart`
   listens. Health systems in production take only an https redirect, so
   with `redirect_uri` set MyChart redirects to
   `https://piekstra.github.io/mychart-cli/callback` instead, this
   repository's `site/callback.html`, which passes the answer on to the
   same address. That address serves a copy of `site/` from
   `piekstra/piekstra.github.io`. Its
   [Terms of Use](https://piekstra.github.io/mychart-cli/terms) and
   [privacy](https://piekstra.github.io/mychart-cli/privacy) pages sit
   beside it.
3. `mychart` exchanges the code (PKCE), registers a key made on this
   computer with the organization (Epic's dynamic client registration), and
   from then on gets access tokens by signing with that key, until the
   access period chosen in MyChart ends. MyChart asks how long to share;
   `auth login` says to choose the longest (1 year on Epic's sandbox).

Tokens and the key are one encrypted file per profile and patient under
`~/.config/mychart/vault/` (`<storage name>/<organization>/<patient>`), sealed
with one key in the macOS Keychain (`piekstra.mychart`, account
`vault-key`), so a newly built mychart asks macOS once, however many
sign-ins it keeps. Nothing secret is written anywhere else. The vault and
each profile's Chrome profile belong to your user on this computer, not
to a config file: a second config that has a profile with the same storage
name is the same login. Sign-ins mychart 0.4 made (a Keychain item each) move in with
`mychart profiles
migrate <NAME>`: no network, no new approval in MyChart.

## Kaiser Permanente

Kaiser's regions are Epic organizations in the directory:
`mychart orgs search kaiser`. Kaiser's front end cannot serve the MyChart page its authorize endpoint
sends the browser to (`/<region>/Authentication/OAuth/Start` answers "Page
Not Found"), so while it fails, mychart opens the same page in lowercase,
which works ([docs/api.md](docs/api.md#kaiser-permanente)).

## Docs

- [docs/registration.md](docs/registration.md): registering your app
- [docs/api.md](docs/api.md): Epic's behaviour and traps, with Epic's wording
- [AGENTS.md](AGENTS.md): working on the code

## License

Copyright (C) 2026 Caleb Piekstra. Licensed under the GNU Affero General Public License, version 3 only (AGPL-3.0-only); see LICENSE. Releases up to and including v0.7.1 were published under MIT OR Apache-2.0.
