# Cindrix Publisher — Owner-approved UX requirements and Windows testing record

Date recorded: 2026-12-20
Authority: owner statements in project discussion; preservation/correction of prior approved direction, not a new feature request.
Scope: Cindrix Publisher product experience built on DesignCraft. Do not conflate the underlying DesignCraft engine with the author-facing Cindrix Publisher workflow.

## AD-018 clarification — complete Standard Mode (approved, permanent)

Standard Mode is a complete, self-sufficient author-facing path from manuscript import through finished book export. A person without professional book-design training must be able to learn the ordinary workflow quickly and complete an entire book without accessing Expert Mode or DesignCraft internals. Advanced engine controls may remain available separately, but no essential book-completion or ordinary layout-repair action may require them.

Standard Mode includes **both** automatic manuscript/book assembly **and** direct visual page editing. They are not mutually exclusive modes, and direct visual editing is not restricted to Expert Mode. Preserve this as the previously approved direction; do not present it as a newly requested feature.

### Required author-facing behavior

- Import manuscript, assemble chapters and book structure, apply formatting, and export a finished publication from Standard Mode.
- Automatically manage pagination, chapter breaks, text flow and wrapping, margins, headers, footers, page numbers, and consistent styles.
- Provide familiar creative-application interaction (Photoshop-like in direct manipulation, **not** in complexity): drag and drop pictures and elements onto pages, select, move, resize and reposition them with immediate visual feedback.
- Image placement and layout edits must interact safely with automatic text wrap, reflow and repagination, rather than overwriting content or silently damaging subsequent pages.
- Offer intuitive contextual tools and discoverable controls, avoiding a steep publishing-specialist learning curve.
- Keep advanced DesignCraft capabilities accessible as optional Expert Mode functionality; Standard Mode must not depend on them for normal author tasks.

### Acceptance implications

Acceptance must include a novice-author, end-to-end Standard Mode scenario: import a realistic manuscript, assemble a book, insert/reposition/resize pictures and other elements visually, observe safe text wrapping and repagination, and export the finished book without Expert Mode. Verify manuscript content preservation, page sequence, TOC/index behavior where applicable, and export fidelity. Passing isolated engine tests does not substitute for this acceptance.

## Historical testing correction — December 15, 2026

The owner reported personally launching DesignCraft on Windows and using its graphical interface in real time, providing live usability feedback. The owner described the interface as resembling Microsoft Publisher and reported comparable perceived stability during that session. Discussions also addressed threaded text, styles, spreads, tables, long-document behavior and publishing exports.

**Record this as completed owner hands-on Windows GUI testing and feedback**, not as merely planned Windows testing and not as Linux CLI-only testing.

**Evidence boundary:** The report of a successful GUI session is not proof that all native dialogs, drag-and-drop interactions, complete Cindrix Publisher book assembly, final exports, or full Windows acceptance scenarios passed. These require separate verification. Do not mark unobserved behaviors as tested, and do not erase completed owner testing when describing remaining gaps.

## Status distinctions and change discipline

For each requirement track separately:
1. Owner-approved product/design requirement.
2. Requirement documented in repository.
3. Feature implemented in code.
4. Feature verified in a relevant test or owner acceptance session.

This record preserves decisions and historical feedback; it does not claim the described full Standard Mode workflow has already been implemented or validated. Before designing or changing an existing feature, audit current code and documentation to avoid re-opening settled decisions or duplicating work.
