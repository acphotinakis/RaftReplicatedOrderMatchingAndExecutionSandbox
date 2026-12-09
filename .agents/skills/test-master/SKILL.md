---
name: test-master
description: Plan, write, assess, or execute behavioral tests within the active Raft sandbox lane. Only implementers write tests or fix failures.
license: MIT
compatibility: opencode
metadata:
  author: https://github.com/Jeffallan
  version: 1.1.0
  domain: quality
  triggers: test, testing, QA, unit test, integration test, E2E, coverage, performance test, security test, regression, test strategy, test automation, test framework, quality metrics, defect, exploratory, usability, accessibility, localization, manual testing, shift-left, quality gate, flaky test, test maintenance
  role: specialist
  scope: testing
  output-format: report
  related-skills: angular-architect, code-reviewer, debugging-wizard, devops-engineer, django-expert, dotnet-core-expert, fastapi-expert, feature-forge, flutter-expert, fullstack-guardian, game-developer, golang-pro, kotlin-specialist, laravel-specialist, legacy-modernizer, nestjs-expert, playwright-expert, prompt-engineer, react-expert, react-native-expert, rust-engineer, swift-expert
  localAdaptation: Raft sandbox lane boundaries and concise workflow
---

# Test master

Follow the active lane:
- Planner: define test strategy and gates.
- Implementer: write tests, fix causes, and rerun gates.
- Reviewer: assess coverage and diagnose failures; report fixes without editing.
- Verifier: execute required gates and assess evidence; do not write/fix tests.

Test observable behavior with specific assertions, deterministic fixtures, and
success/error/boundary cases. Mock external services in unit tests, but preserve
integration coverage where the real boundary is the behavior under test.
Record commands and failures honestly. Investigate flaky tests; never retry
until green and call that proof. Do not weaken assertions or coverage gates.

Load references only when relevant.

| Topic | Reference | Load When |
|-------|-----------|-----------|
| Unit Testing | `references/unit-testing.md` | Jest, Vitest, pytest patterns |
| Integration | `references/integration-testing.md` | API testing, Supertest |
| E2E | `references/e2e-testing.md` | E2E strategy, user flows |
| Performance | `references/performance-testing.md` | k6, load testing |
| Security | `references/security-testing.md` | Security test checklist |
| Reports | `references/test-reports.md` | Report templates, findings |
| QA Methodology | `references/qa-methodology.md` | Manual testing, quality advocacy, shift-left, continuous testing |
| Automation | `references/automation-frameworks.md` | Framework patterns, scaling, maintenance, team enablement |
| TDD Iron Laws | `references/tdd-iron-laws.md` | TDD methodology, test-first development, red-green-refactor |
| Testing Anti-Patterns | `references/testing-anti-patterns.md` | Test review, mock issues, test quality problems |
