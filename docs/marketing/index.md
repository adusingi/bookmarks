---
okf_version: "0.1"
type: Index
title: Launch kit for Bookmarks
description: Positioning, registry listing, post drafts (X/Bluesky, LinkedIn, Show HN), a short demo script and the screenshots to use, for the launch of Bookmarks as a service AI assistants can call.
timestamp: 2026-12-06T15:11:58+09:00
---

# Launch kit

Positioning: **Your bookmarks, open to your AI. Save in one click, ask your agent
later. Open source, one Rust Worker on Cloudflare's free plan.**

Everything here is a draft for the owner; nothing is posted, submitted or
published. The order of the outward steps is in `docs/RUNBOOK.md`, "Publish to
the MCP Registry" (after the cutover).

- [Positioning and facts](/docs/marketing/positioning.md) — what we may and may not claim
- [Registry and directory listing](/docs/marketing/listing.md) — MCP Registry entry text, short and long descriptions
- [Short posts: X and Bluesky](/docs/marketing/posts-short.md)
- [LinkedIn post](/docs/marketing/post-linkedin.md)
- [Show HN](/docs/marketing/show-hn.md)
- [Demo script (45 seconds)](/docs/marketing/demo-script.md)
- [Screenshots to use](/docs/marketing/screenshots.md)
- [Log](/docs/marketing/log.md)

Related: [ticket 09](/docs/rust-agent/tickets/09-distribution-metrics.md), the
[/agents page](https://bookmarks.mobayilo.com/agents) (source
`crates/bookmarks-worker/src/pages/agents.rs`, `templates/agents.html`).

## Notes

Concepts follow OKF v0.1: every file has `type`, `title`, `description` and
`timestamp` (Asia/Tokyo). Types used: `Brief`, `Listing Copy`, `Launch Post`,
`Video Script`, `Asset List`.
