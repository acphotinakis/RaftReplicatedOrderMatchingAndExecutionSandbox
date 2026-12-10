---
name: readme
description: "Create or update an accurate, project-sized README.md with verified setup instructions, runnable commands, and links to detailed references."
---

# README Generator

Write or update a clear, accurate `README.md` tailored to the target repository's stack, scale, and actual manifests.

## When to Use

- Creating a new `README.md` or auditing/updating an existing one.
- Documenting project setup, commands, architecture, or contributor entry points.

## Workflow

1. **Explore & Verify:** Inspect the repository root, manifests (`Cargo.toml`, `pyproject.toml`, `package.json`, `Makefile`, etc.), `.env.example`, and CI configs using [references/detailed-guide.md](references/detailed-guide.md). If a Rails/web-app template is needed, consult [references/rails-template.md](references/rails-template.md).
2. **Clarify Gaps:** Stop and ask the user if the project's core purpose, required non-secret context, or target scope (`root` vs. subproject `README.md`) is ambiguous.
3. **Draft or Update:** Produce only sections supported by observed source files and manifests, using copy-pasteable code blocks and tables. Preserve existing useful sections and legal notices when updating.
4. **Verify Output:** Confirm every command, file path, script name, and relative link exists in the repo and that Markdown fences render cleanly.

## Safety & Verification

- Never invent features, environment variables, deployment targets, or passing test results.
- Never decrypt credentials, open master keys, or copy secrets/production URLs into documentation.
- README generation does not authorize installing dependencies, running migrations, or editing non-doc code.
