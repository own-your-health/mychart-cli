# Security

Report a vulnerability privately through GitHub's "Report a vulnerability"
on this repository. Please do not open a public issue.

## What mychart protects

- **Tokens and keys** live only in the CLI's vault: one encrypted file per
  profile and patient under `~/.config/mychart/vault/` (owner-only,
  XChaCha20-Poly1305, file names hashed), sealed with one key in the OS
  keychain (service `piekstra.mychart`, account `vault-key`). They are
  never printed, logged, written anywhere else, or passed in argv.
- A keychain dialog that is denied, or a keychain out of reach, stops `auth login`
  before its window opens, with nothing changed. `auth logout` and `profiles
  remove` delete by name and need no key. `auth reset` removes every sign-in and
  the vault's key, for every `--config`, and the Keychain items of mychart 0.4
  that the config's `contexts.json` still lists, unread. A command that is still
  running with a sign-in that was removed stops at its next request. No organization is told of a removal.
- **The config** holds no secret. The first storage name written to it leaves a
  copy of the file as it was beside it, `config.json.before-storage-names`
  (owner-only), for going back to a release before.
- **Profiles** keep logins apart: every command that uses a sign-in names
  its profile, with no default, and each profile signs in in its own
  Chrome profile, so one MyChart account's cookies never sign in another.
  The config file holds each profile's patient contexts (patient ids,
  labels, organizations), so mychart writes it owner-only (0600) and
  whole, replacing a file others could read. A config that is a symbolic
  link is written at the link's final target, which takes the same mode,
  and the link stays; `mychart config show` prints
  only the profiles' names and patient counts, so its output can be shared
  to debug a setting.
- **The per-install key**: 3072-bit RSA, made on the computer at sign-in,
  registered with the organization through Epic's dynamic client
  registration. Anyone holding the vault's key and its files can read
  that patient's records until the access period ends; `mychart auth logout` deletes it,
  and MyChart's "Manage My Linked Apps and Devices" revokes it at the
  organization.
- **The sign-in redirect** ends at `127.0.0.1`, and its `state` and PKCE
  verifier are checked, so a code another program catches is useless. With
  `redirect_uri` set, which Epic production needs, it passes through
  `https://piekstra.github.io/mychart-cli/callback` first. That page is
  this repository's `site/callback.html`, served at that address from a
  copy in `piekstra/piekstra.github.io` (this repository's own Pages site
  is `own-your-health.github.io/mychart-cli`), and forwards the query
  unchanged to the listener.
  GitHub's logs can therefore hold each sign-in's one-time `code`, `state`
  and `iss`, never a token or a record. PKCE S256 keeps a logged code
  useless, since the verifier never leaves the computer and the code is
  redeemed once.
  A request to the redirect without this sign-in's `state` (an old tab, a
  web page, another program) is answered and ignored; it cannot end the
  sign-in. One that carries an OAuth error and no `state` may be the
  organization's own refusal, so its error is named on stderr, cut to 200
  characters with every control character replaced.
- **Tokens go only to the organization's own server**, over https (http
  only to this machine): the origin is the one the Keychain's sign-in was
  made at, not the plain-file patient index, and paths, next links and
  attachment URLs on another host are refused or skipped without the token.
- **Files** are created new under a temporary name (`O_EXCL`, `0600`, which
  never follows a symbolic link), synced, and renamed over the target, so a
  file or symbolic link another account plants never receives the records;
  at worst the write fails. `records export -o` streams into its temporary
  file and renames it only once its trailer is written and synced: a
  complete stream replaces `records.ndjson`, one cut short becomes
  `records.incomplete.ndjson` and leaves the last complete export whole, and
  a symbolic link at `records.ndjson` is refused (exit 2).
- **Renewals** are serialized across processes by a refresh lock under
  `~/.config/mychart/`, so two processes never renew one sign-in at once. Every write and
  removal of a sign-in holds it too, and one for a profile that was removed
  meanwhile stores nothing.
- **Records** go to stdout (`--ndjson`), which `medrec import --from
  mychart` runs and reads into its encrypted records folder, or, for Epic's
  sandbox and local test servers only, to a `0600` file. Saved documents are
  `0600`.

`mychart` is read-only: it makes no request that changes a record.
