# README Generator — Stack-Agnostic Guide

Read this guide before drafting or updating a `README.md`. For a long-form Rails/Inertia web-app example, see [rails-template.md](rails-template.md).

## 1. Evidence & Execution Boundary

- Verify every command, script, endpoint, environment variable, and deployment claim against actual manifests and source files.
- Preserve existing useful documentation, badges, and license text during targeted updates.
- Do not install dependencies, run database migrations, edit credentials, or invent unverified deployment targets.
- Never copy secrets, master keys, or production connection strings into a README.

## 2. Codebase Exploration Checklist

Inspect before writing:

- **Manifests & Entry Points:** `Cargo.toml`, `pyproject.toml`, `requirements*.txt`, `package.json`, `go.mod`, `Gemfile`, `Makefile`, and primary CLI/app entry points.
- **Configuration & Environment:** `.env.example` / `.env.sample` (variable names and safe defaults only), CI workflows (`.gitlab-ci.yml`, `.github/workflows/`), and container/deploy configs (`Dockerfile`, `docker-compose.yml`, etc.) if present.
- **Tests & Linters:** Test runner commands, formatting/lint commands, and required virtual environments or toolchains.

## 3. Core README Structure (Keep Only Relevant Sections)

1. **Title & Overview:** 2–3 sentences stating what the project does and who it is for.
2. **Key Features / Capabilities:** Concise bullets grounded in implemented code.
3. **Prerequisites & Installation:** Exact toolchain versions (from manifests) and copy-pasteable setup steps.
4. **Quick Start / Usage:** Minimal runnable command(s) and expected output.
5. **Architecture / Directory Map:** High-level layout only when non-obvious.
6. **Configuration & Commands:** Tables for environment variables and common build/test/lint commands.
7. **Contributing & License:** Link to `CONTRIBUTING.md` and `LICENSE` when present.

## 4. Writing & Verification Checklist

- [ ] Every command is copy-pasteable with language-tagged fences (`bash`, `rust`, `python`, etc.).
- [ ] All referenced file paths, Makefile targets, and relative links resolve in the repository.
- [ ] Unverified or missing deployment/test targets are omitted or explicitly marked unknown.
- [ ] Long READMEs (>200 lines) include a linked Table of Contents at the top.
