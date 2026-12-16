# Cindrix Publisher: governance

Established 2026-12-15 under the Foundation Establishment directive. This directory (`cindrix/`) is the only
place Cindrix-specific project documents live. Upstream files are preserved so upstream releases keep
merging cleanly. Author-approved instruction-only exceptions are recorded in `REGISTERS.md` section 3:
a one-line pointer in `CLAUDE.md` and the repository-specific Standard Mode completeness rule appended to
`AGENTS.md` outside the protected upstream standards block.

| Document | Holds |
|---|---|
| `GOVERNANCE.md` (this file) | Purpose and scope, architecture and restrictions, rules, Anti-Hamster Protocol, production acceptance criteria |
| `REGISTERS.md` | Author decisions, master project register, upstream baseline and integration, code reuse and provenance, licensing and attribution |
| `ASSESSMENT.md` | Source-level capability matrix, build and test evidence, long-document findings, roadmap and effort |
| `HANDOFF.md` | Current state and the next execution step. Overwritten each session, never appended |

Upstream documents stay authoritative for how the engine works: `docs/architecture.md`, `docs/agents.md`,
`docs/mcp.md`, `docs/gaps.md`. Do not copy their content here; link to it.

## 1. Purpose and scope

Cindrix Publisher is a standalone, offline-first, universal desktop publishing application for Windows,
built by extending DesignCraft. It is for in-house production of rulebooks, adventures, novels, cookbooks,
manuals, reference and educational books, and short documents. The first major production target is the
Blackbox Protocol Core Player's Handbook (about 350 pages). Blackbox Protocol is a test manuscript, never an
application dependency or a hardcoded format.

The Cindrix additions are a publication management, theme management and automated book production layer on
top of the DesignCraft engine. Everything else is upstream DesignCraft, reused as is.

## 2. Architecture (approved, AD-001)

DesignCraft is the application foundation and publishing engine. It is extended, not replaced. The
layers and crates are described in `docs/architecture.md`; `cargo xtask layers` enforces them. The native
document model (`crates/doc`), composition engine (`crates/compose`), renderer, egui interface,
command registry (`crates/engine/src/cmd`), CLI and MCP server are all retained.

New Cindrix code goes in new files and crates, registered through the existing command architecture, so
the GUI, the CLI and MCP reach it the same way and upstream files change as little as possible.

## 3. Architectural restrictions (mandatory)

1. No wholesale application rewrite.
2. No replacement of the DesignCraft publishing engine.
3. No unnecessary replacement of the existing interface.
4. No mandatory browser-based rendering engine.
5. No mandatory Vivliostyle, Homebrewery, Tauri, Svelte or Node.js publishing runtime.
6. No custom CSS interpreter unless separately justified and explicitly approved.
7. No hardcoded genre-specific application functionality.
8. No mandatory cloud services or online accounts.
9. No unnecessary repository restructuring.
10. No duplication of existing DesignCraft functionality.
11. No speculative features outside the approved production scope.
12. No silent loss, alteration or truncation of manuscript content.
13. No removal of working upstream functionality without approval.
14. No modifications to unrelated Cindrix or Blackbox repositories.
15. No unapproved changes to licensing or upstream attribution.

Preserve the ability to merge future upstream improvements.

## 4. Two rule sets: upstream and Cindrix

**Upstream rules** are in `AGENTS.md` (copied from storytold/craft-contrib, "do not edit this copy"). They stay
in force for all code in this repository. The ones that most affect Cindrix work:

- Everything is a registered command; panels change state only through commands (rule 14). Cindrix features
  must work from the CLI and MCP as well as the GUI.
- Clean room (rules 23 to 26): no copying other products' code, assets or wording, no reading GPL, LGPL or AGPL
  source, every asset has recorded provenance, every new dependency's licence must be on the approved list.
- No `unsafe`, no lint silencing, no panics in non-test code, no deleting or weakening tests (rules 13, 31).
- Features must not present partial behaviour as success (rule 15). Cindrix preflight and assembly report what
  they skipped.
- Agent entry points need `--automation-read-root` and `--automation-write-root` (rule 18).
- Checks before a change is reported done: `cargo test -p <crate>`, `cargo clippy -p <crate> --all-targets -- -D warnings`,
  `cargo xtask layers`, `cargo xtask assets`. Never report a check that did not run as passed (rule 33).

**Cindrix rules** are the ones in this file and in `REGISTERS.md`, including the repository-specific
[Standard Mode completeness rule (AD-018)](../AGENTS.md#cindrix-publisher-standard-mode-completeness-ad-018). Where a Cindrix rule and an upstream rule
differ, the stricter applies, and the difference is recorded as an author decision.

Upstream rules that are about contributing to upstream (claiming issues, opening PRs against
storytold/designcraft, review turnaround) do not govern work in this repository. The author's directive does.
The upstream approval rule (rule 4) is kept: ask the author before anything a new commit cannot undo.

Reference only: `Stormchyld2/ttrpg-foundations` supplied the Anti-Hamster Protocol and the register
discipline below. Its tabletop-specific rules (paper-playability, GM-only disclosure, canon) are not
imported.

## 5. Anti-Hamster Protocol (adapted for software)

- Reuse before developing. Search the command list and source first; a claim that a feature is missing needs a
  search that shows it.
- Verify once, at the right level. Do not re-survey capabilities already recorded in `ASSESSMENT.md`.
- Every finding has a persistent ID, evidence, required work, acceptance criteria and a status. Rediscovery is
  not a new finding.
- Do not reopen an approved decision without new substantive evidence.
- No artificial approval gates. Registers, reclassification and deferral are not progress; closure needs
  implemented and verified work, or an evidence-based out-of-scope disposition.
- No circular audits. Remediate known deficiencies when authority exists.
- Do not expand scope to fix unrelated upstream defects. Record them in the matrix with a disposition.
- Consolidate related work into development packages. Keep going through independent tasks; escalate only
  genuine blockers and decisions that need author authority.
- Green compilation, CI or tests do not establish completeness. The evidence labels are:
  **R** runtime-verified here, **S** source-confirmed, **D** documentation-only claim, **U** unmerged upstream
  proposal, **I** inferred, **Q** unresolved question. Never promote an item to R without running it, and never
  claim Windows, GUI, printing or packaging behaviour that was not tested.

## 6. Production acceptance criteria

Each workflow must be demonstrated end to end before the application is called production-ready. Status is
updated here only with evidence recorded in `ASSESSMENT.md`.

| ID | Workflow | Status 2026-12-15 |
|---|---|---|
| A | Create and export a two-page handout using an installed theme | Not started (no theme system) |
| B | Import and compose a ~300-page single-column novel with chapters and continuous pagination | Partial: 447-page Markdown flow, save, reopen and PDF export run headless (R, debug build); no chapter organisation or theme |
| C | Import and compose a ~350-page rulebook: mixed columns, custom master pages, tables, artwork, reusable callouts, cross-references, TOC, index | Not started. Master pages inherit through autoflow (R); TOC works but overflows its single frame (R); index and cross-references untested at book scale |
| D | Stable edit, save, reopen, repaginate and export of a ~500-page publication | Partial: headless only on a debug build. GUI responsiveness unverified |
| E | Add a compatible theme folder and use it without recompiling | Not started |
| F | Save a design as a reusable theme and apply it to another manuscript | Not started |
| G | Revise a manuscript and regenerate without silent loss or destroying manual design | Not started. Linked-story update replaces local edits (S), the main design risk |
| H | Produce and validate output against an identified commercial print specification | Blocked on PD-007 (no printer specification named) |
| I | Complete normal workflow with no internet access | Not verified. Headless runs here used no network; the GUI update checker is unverified |
| J | Usable standalone or portable Windows distribution, verified on a clean Windows environment | Not started. Cannot be verified from this Linux sandbox |

Passing this table is the definition of done. Nothing else is.
