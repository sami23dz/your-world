# Architecture and design decision records

Use this folder for significant decisions that affect architecture, APIs, save formats, platform support, rendering strategy or long-term project direction.

## When to create a record

Create a record when a decision changes a public/internal contract other systems depend on, adds a major dependency or pipeline, changes save/mod compatibility or platform requirements, or selects one approach among meaningful alternatives with long-term consequences. Do not create a record for every small implementation detail.

## Template

~~~md
# ADR-NNN: Short decision title

- Status: proposed | accepted | superseded | rejected
- Date:
- Decision owner: Sami
- Contributors:

## Context
What problem or constraint requires a decision?

## Options considered
What realistic alternatives were evaluated?

## Decision
What was chosen? This section is authoritative only after Sami accepts it.

## Consequences
Benefits, costs, risks and migration/compatibility implications.

## Evidence
Links to relevant code, tests, measurements or reviews.

## Supersedes / superseded by
Related decision records, if any.
~~~

Reviews and worker recommendations are not accepted decisions. Record only decisions Sami has explicitly approved. Link the ADR from the relevant design or architecture page.
