<script lang="ts">
  let { items }: { items: readonly { name: string; path: string }[] } = $props();
</script>

<nav class="breadcrumbs" aria-label="Навигационная цепочка">
  <ol>
    {#each items as item, index (item.path)}
      {#if index === items.length - 1}
        <li class="sr-only" aria-current="page">{item.name}</li>
      {:else}
        <li>
          {#if index > 0}<span aria-hidden="true">/</span>{/if}
          <a class="text-link" href={item.path}>{item.name}</a>
        </li>
      {/if}
    {/each}
  </ol>
</nav>
