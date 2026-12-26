# DEFENSE: Gravity Launcher

> Drafted by an AI assistant. The field guide asks the maintainer to rewrite this in their own words before relying on it.

**What it does.** It installs and updates Google's three Antigravity apps on a Linux system that has no official package. It also lets you go back one version.

**How it works.** Feed, download as user, password prompt, root copies the file and checks it against a checksum it fetched itself, unpack into a new folder, switch one link.

**Key decisions and why.**
- Feeds, not the web page: the page changed and broke the older script, and it has no checksums.
- The helper fetches the checksum: whoever can swap the file could also swap a checksum passed as an argument.
- AppImage for the desktop app: it is the only variant with a published checksum.
- Versioned folders: atomic switch, easy rollback.

**Data structures and why.** The folders on disk are the state. A database could disagree with them; a symlink cannot.

**How a malicious actor could abuse it.** By getting root to install something else. They would need to control Google's feed over HTTPS. Details in [THREAT.md](../THREAT.md).

**Where it fails and how we notice.** Google changes a feed. A daily CI job reads the live feeds and fails.

**What I would change with more time.** Sign the RPM and host a zypper repository for the launcher itself, support proxies in the helper, and add a per-user install mode.
