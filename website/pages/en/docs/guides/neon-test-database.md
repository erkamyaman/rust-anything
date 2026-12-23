---
title: Use a Neon branch as the test database
description: Check a Rust rewrite of a Postgres app against a Neon branch that resets before every run. Compare the answers and the rows each request leaves behind.
---

# Use a Neon branch as the test database

<p class="sponsored-by">Sponsored by <a href="https://neon.com" rel="sponsored"><img class="on-light" src="/brands/neon.svg" width="84" height="24" alt="Neon"><img class="on-dark" src="/brands/neon-dark.svg" width="84" height="24" alt="Neon"></a></p>

**Record the old server on a Neon branch, reset the branch before every run, and compare the rows each request leaves behind.** A rewrite can return the right JSON and still write the wrong row. Comparing the database catches that.

A Neon branch is a copy of a Postgres database that you can reset to its parent with one command. The connection string stays the same after a reset, so nothing in your app changes.

## What you need

- Rust Anything ([install](/docs/introduction/install)).
- A free [Neon](https://neon.com) account and its command line tool: `npm i -g neon@latest`, then `neon login`.
- `psql`, from any Postgres install.
- An app that reads its database address from a variable such as `DATABASE_URL`.

## 1. Make a branch for tests

Put your tables and a few made-up rows on the project's main branch. Then make a child branch that only the tests use:

```sh
export NEON_PROJECT_ID=<your project id>
neon branches create --name rust-anything-test
export DATABASE_URL="$(neon connection-string rust-anything-test)"
```

Use made-up data. The rows are saved in your repository as part of the recording, so never do this with a copy of production.

The branch must be a child of another branch. A root branch, which includes a schema-only branch, has no parent to reset to.

## 2. Say what to compare

`dump.sql` prints every table the app writes, in a fixed order:

```sql
\echo notes
SELECT * FROM notes ORDER BY id;
```

A table you leave out is not compared, so list them all.

`requests.jsonl` holds the requests to send. They run in order of their names:

```json
{"name":"01-list","path":"/notes"}
{"name":"02-add","method":"POST","path":"/notes","headers":{"content-type":"application/json"},"body":"{\"title\":\"Water the plants\"}"}
{"name":"03-finish","method":"POST","path":"/notes/1/done"}
{"name":"04-list-again","path":"/notes"}
```

## 3. Record the original

```sh
rust-anything app record . --http --no-traps --inputs requests.jsonl \
  --db-reset 'neon branches reset rust-anything-test --parent' \
  --db-dump 'psql "$DATABASE_URL" -X --csv -f dump.sql' \
  -- node server.js
rust-anything app replay .     # the original must pass 100%
```

`--db-reset` runs before each start of the server. `--db-dump` runs after each request, and its output is saved next to the answer. Both commands are saved with the recording as you typed them. Keep the single quotes: they keep the password in `DATABASE_URL` out of your repository.

## 4. Check the rewrite

```sh
rust-anything app replay . --build ./target/release/server
```

The branch is reset, the Rust server gets the same requests, and both the answers and the rows are compared. This is the result for a build that answers `"done": true` without saving it:

```text
2/4 cases passed
- 03-finish: effects (text)
- 04-list-again: body $[0].done (value), effects (text)
```

`effects` is the database. The answer to `03-finish` was right, and the row was not.

## In CI

Save `NEON_API_KEY` and `NEON_PROJECT_ID` as secrets, so the `neon` command does not ask you to sign in. Give each job its own branch, because two jobs that reset the same branch break each other. In GitHub Actions, the run ID alone is shared by every job and every rerun, so add the attempt, the job and its place in the matrix:

```yaml
- name: Check the rewrite on a Neon branch
  env:
    NEON_API_KEY: ${{ secrets.NEON_API_KEY }}
    NEON_PROJECT_ID: ${{ secrets.NEON_PROJECT_ID }}
    TEST_BRANCH: ci-${{ github.run_id }}-${{ github.run_attempt }}-${{ github.job }}-${{ strategy.job-index }}
  run: |
    neon branches create --name "$TEST_BRANCH" --expires-at "$(date -u -d '+1 hour' +%Y-%m-%dT%H:%M:%SZ)" > /dev/null
    export DATABASE_URL="$(neon connection-string "$TEST_BRANCH")"
    rust-anything app replay . --build ./target/release/server
```

`> /dev/null` keeps the new branch's password out of the job log. The recording saves the reset command, so name the branch with a variable when you record: `neon branches reset "$TEST_BRANCH" --parent`. The branch deletes itself when it expires.

## Good to know

- A reset replaces the whole branch, tables and rows, and cuts open connections for a moment. Reset only a branch made for tests.
- A branch that has children of its own cannot be reset this way.
- Each run of these four requests took about 8 seconds on a free Neon project. The reset happens once per run, not once per request.
- An id or a time that changes on every run is ignored where two runs of the original differ. [`--normalize`](/docs/whole-apps/record-replay) covers the rest.

## Questions

### Does this test my production database?

No. It runs on a branch made for tests, with rows you made up. Point `DATABASE_URL` at that branch only.

### Is comparing the answers not enough?

No. A build that answers correctly and never saves passes a check that reads only the answers. [What it can't catch](/docs/concepts/limits) lists what else stays unchecked.

Next: [Check HTTP parity](/docs/migrate/http-server-parity) · [Servers](/docs/whole-apps/servers) · [Rollout](/docs/guides/rollout)
