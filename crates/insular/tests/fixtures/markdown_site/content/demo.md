---
title: Demo
layout: base
count: 3
---

# Demo page

<link rel="insular-import" href="../components/card/card.html">
<link rel="insular-import" href="../components/counter/counter.html">

<card title="{{ title }}" class="highlight">
  <p>Child paragraph.</p>
  <template slot="footer"><small>Footer note</small></template>
</card>

<counter :island="counter" count="{{ count }}">
</counter>
