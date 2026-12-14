<script lang="ts">
  import type { Health } from '../types';
  import { t } from '../i18n/index.svelte';
  let { health, percent = null }: { health: Health; percent?: number | null } = $props();
</script>

<span class="chip c-{health}">{t(`status.${health}`)}{percent != null ? ` ${percent}%` : ''}</span>
