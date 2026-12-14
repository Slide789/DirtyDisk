<script lang="ts">
  let { size = 18 }: { size?: number } = $props();
</script>

<span class="logo">
  <span class="mark stripe" style:width="{size}px" style:height="{size}px" aria-hidden="true"></span>
  <span class="word">DIRTYDISK</span>
</span>

<style>
  .logo {
    display: inline-flex;
    align-items: center;
    gap: 10px;
  }
  .mark {
    display: inline-block;
    border: 1px solid var(--accent);
  }
  .word {
    font-family: var(--font);
    font-weight: 700;
    letter-spacing: 0.14em;
    font-size: 16px;
  }
</style>
