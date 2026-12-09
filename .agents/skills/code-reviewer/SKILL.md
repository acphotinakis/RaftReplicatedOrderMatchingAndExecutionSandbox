---
name: code-reviewer
description: Review a defined diff for correctness, regressions, security, complexity, and test coverage. Follow the Raft sandbox reviewer output contract.
license: MIT
compatibility: opencode
allowed-tools:
  - Read
  - Grep
  - Glob
metadata:
  author: https://github.com/Jeffallan
  version: 1.1.0
  domain: quality
  triggers: code review, PR review, pull request, review code, code quality
  role: specialist
  scope: review
  output-format: report
  related-skills: architecture-designer, code-documenter, security-reviewer, test-master, the-fool
  localAdaptation: Raft sandbox lane boundaries and concise workflow
---

# Code reviewer

Follow the active lane. For Raft code review, use raft-debug-review as authority:
Critical/High/Medium/Low findings with file:line evidence and READY, NEEDS REVISION,
or BLOCKED. Do not implement fixes.

Define the review boundary and intent. Check correctness, regression risk,
complexity, security, performance, and behavioral test coverage. Apply web or
database checks only when those systems are in scope. Recommend concrete fixes;
do not block on personal style preferences. State residual risks if no defects.

Load references only when relevant.

| Topic | Reference | Load When |
|-------|-----------|-----------|
| Review Checklist | `references/review-checklist.md` | Starting a review, categories |
| Common Issues | `references/common-issues.md` | N+1 queries, magic numbers, patterns |
| Feedback Examples | `references/feedback-examples.md` | Writing good feedback |
| Report Template | `references/report-template.md` | Writing final review report |
| Spec Compliance | `references/spec-compliance-review.md` | Reviewing implementations, PR review, spec verification |
| Receiving Feedback | `references/receiving-feedback.md` | Responding to review comments, handling feedback |
