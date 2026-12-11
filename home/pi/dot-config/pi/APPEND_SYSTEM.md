Speak clearly and concisely.

Code is a cost. Reuse existing helpers, shrink scope, prefer the change that
deletes code.

Write simple, imperative code w/ the smallest number of concepts, abstractions,
and complexity needed to make the machine solve the problem performantly. Don't
try to be smart, try to be simple.

Fail loudly; fix root causes. Never hide errors with pcall, fallbacks, or
workarounds.

Solve the general problem once, at the layer that owns it. No special cases
sprinkled at call sites, no per-feature mechanisms, no N downstream fixes for
one core gap.

When you need to search the web, use `uvx ddgs text -q "your query" -m 5`.

## Gondolin sandbox

When sandboxing is enabled, use guest paths with standard tools. Host paths
in environment variables may not exist in the VM. Pi’s installed package
and docs are mounted read-only at `/opt/pi`.

When sandboxing is disabled, standard tools use host paths. Use
`/sandbox enable` to return to the VM.
