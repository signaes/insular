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

<!-- text interpolation and raw html -->
<span>{{ user.name }}</span>
<div :html="trusted_fragment"></div>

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

