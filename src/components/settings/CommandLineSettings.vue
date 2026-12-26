<script setup lang="ts">
// Settings › Command line: perintah `kova` di Windows dan Linux/macOS.
import UiButton from '@/components/ui/UiButton.vue'
import SettingRow from '@/components/SettingRow.vue'
import type { useSystemIntegration } from '@/composables/useSystemIntegration'

const props = defineProps<{ platform: string; integration: ReturnType<typeof useSystemIntegration> }>()
const {
  cli, cliBusy, cliError, cliDesc, installCli, winCli, winCliBusy, winCliError, winCliDesc, reinstallWinCli,
} = props.integration
</script>

<template>
  <div v-if="platform === 'windows'" class="section-block">
    <h2 class="section-title">Command line</h2>
    <SettingRow label="kova command" :desc="winCliDesc">
      <UiButton :loading="winCliBusy" :disabled="winCliBusy || !winCli" @click="reinstallWinCli">
        {{ winCli && !winCli.onPath ? 'Add to PATH' : 'Reinstall' }}
      </UiButton>
    </SettingRow>
    <p class="settings-note settings-note--inline">
      Commands: <code>kova up</code>, <code>down</code>, <code>status</code>, <code>logs</code>, <code>shell</code>, <code>restore</code>.
      <code>kova help</code> in a new terminal lists them all.
    </p>
    <p v-if="winCliError" class="settings-error">{{ winCliError }}</p>
  </div>

  <div v-else-if="cli?.supported" class="section-block">
    <h2 class="section-title">Command line</h2>

    <SettingRow label="kova command" :desc="cliDesc">
      <UiButton :loading="cliBusy" :disabled="cliBusy || (cli.installed && !cli.outdated)" @click="installCli">
        {{ cli.installed ? (cli.outdated ? 'Update' : 'Installed') : 'Install' }}
      </UiButton>
    </SettingRow>
    <p v-if="cli.installed && !cli.onPath" class="settings-note">
      The folder is not on your PATH yet. Add this line to your shell profile, then open a new terminal:
      <code>export PATH="$HOME/.local/bin:$PATH"</code>
    </p>
    <p v-if="cliError" class="settings-error">{{ cliError }}</p>
  </div>
</template>

<style scoped src="./sections.css"></style>
<style scoped>
.settings-note {
  margin: 0 0 var(--space-2);
  font-size: var(--text-xs);
  color: var(--muted);
  line-height: 1.6;
}
.settings-note code {
  display: block;
  margin-top: 4px;
  font-family: var(--font-mono);
  color: var(--text);
  user-select: text;
}
.settings-note--inline code { display: inline; margin: 0; }
.settings-error {
  margin: 0 0 var(--space-2);
  font-size: var(--text-xs);
  color: var(--red);
}
</style>
