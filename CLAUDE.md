# CLAUDE.md

See **[AGENTS.md](AGENTS.md)**, the canonical guide for this repo. Claude-specific notes:

- Real records and sign-ins: follow AGENTS.md's "Medical data" section.
  Reading real records is allowed when the work needs it, within its
  limits on where real data may go; sign-ins are filled into the window
  `mychart auth login` opened, on the organization's MyChart host or an
  identity-provider host `docs/api.md` records, from the password manager
  over stdin.
- If a `mychart` call hangs, it is waiting on a Keychain approval. Stop
  calling it; a retry only raises another dialog.
- Read `docs/api.md` before changing sign-in or export, and update it in the
  same change.
