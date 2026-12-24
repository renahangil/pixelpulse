# Release security risk register — 1.2.0.0

Recorded 2026-12-24 after approved F1 remediation (PR #4, merge 485bf64a83873625353e922a8c7cf1a7c19e2e95). No advisory ignore or manual dismissal was introduced. Audit PASS means no vulnerability errors, not absence of risk.

| ID | Finding | Action before release | Status |
| --- | --- | --- | --- |
| SR-01 | glib 0.18.5 unsound, RUSTSEC-2024-0429 (fixed >=0.20) | Verify Windows target reachability via cargo tree/metadata; if reachable, prioritize safe compatible remediation and regression tests; otherwise document target evidence. | Open |
| SR-02 | Unmaintained chrono 0.4.45, proc-macro-error 1.0.4, zbus_names 4.3.5, zvariant 5.15.1, zvariant_derive 5.15.1 | Identify Windows dependency paths and maintained upstream alternatives; avoid blanket upgrades; record disposition and test. | Open |
| SR-03 | Yanked pin-project-lite 0.2.17, serde/serde_core/serde_derive 1.0.229 | Review safe compatible replacements, Cargo resolver and license changes before release. | Open |
| SR-04 | Main ruleset requires CodeQL but has no explicit required CI checks | Consider required check names after stable execution; owner approval required before ruleset modification. | Open |
| SR-05 | Dependabot alert #2 | GitHub shows Fixed; bot closed as completed at 17:27 GMT-3 on 2026-12-24, comparison 64c25fa..485bf64. [Alert evidence](https://github.com/renahangil/pixelpulse/security/dependabot/2). | Closed automatically |
| SR-06 | Third-party notices | Reconcile all distributed dependency licenses before Store submission. | Open |

Owner: Renahan Gil. Track via PP-183, PP-186 and PP-185. Record evidence and obtain explicit acceptance for any unresolved release residual, without weakening main protections.
