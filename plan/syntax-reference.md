## Appendix A — Syntax quick reference


```html
<!-- imports (top level of a fragment, or direct children of <head>) -->
<link rel="insular-import" href="./card.html">

<!-- interpolation -->
<p>{{ user.name }}</p>
<a href="/u/{{ user.id }}">Profile</a>

<!-- conditionals -->
<div :if="user.active">Active</div>
<div :else-if="user.pending">Pending</div>
<div :else>Inactive</div>

<!-- iteration -->
<li :each="item in items">{{ item }}</li>
<li :each="(item, i) in items">{{ i }}: {{ item }}</li>

<!-- text interpolation, ternaries, and raw html -->
<span>{{ user.name }}</span>
<p>{{ user.active ? 'Active' : 'Inactive' }}</p>
<div :html="trusted_fragment"></div>

<!-- expression literals and class normalization -->
<div
  class="{{ ['panel', user.closing && 'panel--closing', { 'is-open': user.open }] }}"
  aria-expanded="{{ user.open ? 'true' : 'false' }}"
  hidden="{{ user.closed }}"
></div>

<!-- built-in motion component -->
<link rel="insular-import" href="insular:motion">
<motion as="div" initial="{{ { opacity: 0 } }}" animate="{{ { opacity: 1 } }}"
  while-hover="{{ { scale: 1.05 } }}" transition="{{ { duration: 0.25 } }}"></motion>

<!-- SVG motion targets and path presets -->
<motion as="svg" viewBox="0 0 100 20" role="img" aria-label="Progress">
  <motion as="path" d="M2 10 H98" fill="none" stroke="currentColor"
    path-draw="{{ { from: 0, to: 1 } }}"></motion>
  <motion as="circle" cx="2" cy="10" r="2"
    path-follow="{{ { path: 'M0 0 L96 0', from: 0, to: 1 } }}"></motion>
</motion>

<!-- component invocation -->
<card user="{{ user }}" id="main" class="wide">
  <p>Default slot</p>
  <template slot="footer"><small>Footer</small></template>
</card>

<!-- fragment -->
<template :if="show">
  <p>One</p>
  <p>Two</p>
</template>

<!-- island -->
<card :island="user-card" user="{{ user }}"></card>

<!-- slots (definition side) -->
<slot>Fallback</slot>
<slot name="footer">Fallback</slot>
```


Expressions support paths, literals, calls, `!`, `&&`, `||`, `??`, comparisons,
the right-associative conditional `?:`, and array/object literals. `class`
arrays and object maps normalize to space-separated names; other object/array
attribute values render as compact JSON with recursively sorted keys. Empty
lists and maps are falsy. Quoted strings inside expressions may contain `{{` or
`}}` without closing the interpolation.

TSX components lower `class` arrays/maps, `hidden`, `aria-*` string ternaries
and text ternaries to the same expressions. Any `style` expression that may
evaluate to an object or array (including ternary, `&&`/`||`/`??`, or nested
literals) is rejected with a `file:line:col` diagnostic; use design tokens,
classes, or motion instead. `false` and `null` child values render nothing on
both server and client.
