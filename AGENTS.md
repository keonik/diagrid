# Comments

No new comments. A reason goes in a name, a test name, an ADR or a `wiki/decision-*.md` page.
`scripts/comments.sh check` fails when a file has more comments than `comment-baseline.json` allows, or fewer (stale
baseline); then run `scripts/comments.sh baseline`. A renamed file carries its baseline entry by hand.
