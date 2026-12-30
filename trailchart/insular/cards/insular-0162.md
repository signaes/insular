+++
id = "insular-0162"
title = "Render TSX component initial state in site builds"
state = "done"
owner = "hermes"
attempts = 1
created = "2026-12-30T08:00:51Z"
+++

The TSX template lowerer emits state.* references (for example state.kind), and insular test injects each component manifest's state initial/variants into fixture props before rendering, but the site build and runtime ViewEngine render a component invocation with only its explicit props; state.* resolves empty for stateful TSX components in built pages and runtime view renders. Provide the manifest state initial value as the default state props for precompiled TSX components during page and fragment rendering (explicitly passed state must win), with tests covering pages, fragments and nested TSX imports. Keep card and fixtures app-agnostic.

## Done evidence

Precompiled TSX component definitions now carry their manifest state.initial as default state props; explicit state props win. TsxValue converts full JSON literals to template Values; site build and Peninsular runtime aliases attach initial state; tests cover default/explicit state, page rendering, and conversion; full check.sh passed (100% lines/functions).
