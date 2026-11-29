# CLAUDE.md

See **[AGENTS.md](AGENTS.md)**, the canonical guide for this repo. Claude-specific notes:

- The owner allows reading and exploring their real records when the work
  needs it. Keep real data out of tracked files, commits, PRs and issues;
  tests and fixtures stay synthetic (the mock, `make mock`, or Epic's
  sandbox).
- Sign-ins: start `mychart auth login` yourself and fill the user id and
  password from the owner's password manager over stdin, never in argv or
  output. The owner clicks every consent and sharing approval, picks the
  patient when it needs judgement, approves macOS dialogs, and gives codes
  sent by text.
- If a `mychart` call hangs, it is waiting on a Keychain approval. Stop
  calling it; a retry only raises another dialog.
- Read `docs/api.md` before changing sign-in or export, and update it in the
  same change.
