# Release security risk register — 1.2.0.0

Recorded 2026-12-24 after approved F1 remediation (PR #4, merge 485bf64a83873625353e922a8c7cf1a7c19e2e95). No advisory ignore or manual dismissal was introduced. Audit PASS means no vulnerability errors, not absence of risk.

| ID | Finding | Action before release | Status |
| --- | --- | --- | --- |
| SR-01 | glib 0.18.5 unsound, RUSTSEC-2024-0429 (fixed >=0.20) | Resolver run 51989973791: absent Windows, present Linux; GTK ^0.18 blocks 0.20. Track supported upgrade; Ubuntu release gate. | Windows residual accepted by owner on 2026-12-26; Linux gate remains |
| SR-02 | Unmaintained chrono 0.4.45, proc-macro-error 1.0.4, zbus_names 4.3.5, zvariant 5.15.1, zvariant_derive 5.15.1 | Absent Windows; chrono optional and absent Linux, remaining four present Linux. Opener ^5.9 blocks zbus 6; track upstream migration matrix. | Windows residual accepted by owner on 2026-12-26; Linux gate remains |
| SR-03 | Yanked pin-project-lite 0.2.17, serde/serde_core/serde_derive 1.0.229 | Cargo resolved pin-project-lite 0.2.19 and Serde family 1.0.230, exact lock delta hash verified; full CI and license reconciliation required. | Candidate remediation confirmed by owner acceptance of CI #48; no merge yet |
| SR-04 | Main ruleset requires CodeQL but has no explicit required CI checks | Consider required check names after stable execution; owner approval required before ruleset modification. | Open |
| SR-05 | Dependabot alert #2 | GitHub shows Fixed; bot closed as completed at 17:27 GMT-3 on 2026-12-24, comparison 64c25fa..485bf64. [Alert evidence](https://github.com/renahangil/pixelpulse/security/dependabot/2). | Closed automatically |
| SR-06 | Third-party notices | Reconcile all distributed dependency licenses before Store submission. | Open |

Owner: Renahan Gil. Track via PP-183, PP-186 and PP-185. Record evidence and obtain explicit acceptance for any unresolved release residual, without weakening main protections.

F3.7.1 migration and target evidence: [dependency matrix](architecture/DEPENDENCY-REMEDIATION-F3.7.1.md), [resolver run](https://github.com/renahangil/pixelpulse/actions/runs/51989973791). No audit exclusions introduced.

Owner explicitly accepted F3.7.1 evidence, the six CI #48 checks and the six residual warnings on 2026-12-26. Acceptance applies to the current Windows target, not a Linux release, and does not authorize publishing or weakening protections. License reconciliation and any new advisories remain release gates.
