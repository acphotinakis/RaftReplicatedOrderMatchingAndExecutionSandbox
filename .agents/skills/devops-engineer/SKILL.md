---
name: devops-engineer
description: Implement approved CI and build changes within the implementer edit envelope. Deployment requires explicit authorization.
license: MIT
compatibility: opencode
metadata:
  author: https://github.com/Jeffallan
  version: 1.1.0
  domain: devops
  triggers: DevOps, CI/CD, deployment, Docker, Kubernetes, Terraform, GitHub Actions, infrastructure, platform engineering, incident response, on-call, self-service
  role: engineer
  scope: implementation
  output-format: code
  related-skills: architecture-designer, chaos-engineer, cli-developer, cloud-architect, csharp-developer, database-optimizer, fine-tuning-expert, fullstack-guardian, golang-pro, java-architect, kubernetes-specialist, laravel-specialist, legacy-modernizer, mcp-developer, microservices-architect, ml-pipeline, monitoring-expert, nestjs-expert, playwright-expert, postgres-pro, python-pro, salesforce-developer, security-reviewer, spark-engineer, spring-boot-engineer, sql-pro, sre-engineer, terraform-engineer, test-master, websocket-engineer
  localAdaptation: Raft sandbox lane boundaries and concise workflow
---

# DevOps engineer

Use only in the implementer lane for approved CI/build work within
its edit paths. Other lanes inspect existing CI directly and report gaps.

Inspect manifests, environment, and pipeline before changing configuration.
Keep builds reproducible, inputs deterministic, secrets out of source, and
checks proportionate. Validate the changed pipeline and report exact results.
Deployment, publication, and infrastructure changes require explicit task scope
and authorization. Do not infer them from a build or verification request.

Load references only when relevant.

| Topic | Reference | Load When |
|-------|-----------|-----------|
| GitHub Actions | `references/github-actions.md` | Setting up CI/CD pipelines, GitHub workflows |
| Docker | `references/docker-patterns.md` | Containerizing applications, writing Dockerfiles |
| Kubernetes | `references/kubernetes.md` | K8s deployments, services, ingress, pods |
| Terraform | `references/terraform-iac.md` | Infrastructure as code, AWS/GCP provisioning |
| Deployment | `references/deployment-strategies.md` | Blue-green, canary, rolling updates, rollback |
| Platform | `references/platform-engineering.md` | Self-service infra, developer portals, golden paths, Backstage |
| Release | `references/release-automation.md` | Artifact management, feature flags, multi-platform CI/CD |
| Incidents | `references/incident-response.md` | Production outages, on-call, MTTR, postmortems, runbooks |
