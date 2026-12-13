<script setup lang="ts">
import { onBeforeUnmount } from 'vue'
import { db } from '../store'
import Modal from './Modal.vue'
onBeforeUnmount(() => db.sshPrompt?.answer(false))
</script>

<template>
    <Modal v-if="db.sshPrompt" title="Trust this SSH host?" role="alertdialog" width="520px"
      describedby="ssh-host-prompt" @close="db.sshPrompt.answer(false)">
      <div id="ssh-host-prompt" class="kd-dbody">
        <span>Verify the fingerprint with the server administrator before saving it to ~/.ssh/known_hosts.</span>
        <code class="kd-mono ssh-key">{{ db.sshPrompt.host.host }} (port {{ db.sshPrompt.host.port }})</code>
        <code class="kd-mono ssh-key">{{ db.sshPrompt.host.fingerprint }}</code>
      </div>
      <template #foot>
        <span class="kd-sp"></span>
        <button type="button" class="kd-btn quiet" data-autofocus @click="db.sshPrompt?.answer(false)">Cancel</button>
        <button type="button" class="kd-btn pri" @click="db.sshPrompt?.answer(true)">Trust and save</button>
      </template>
    </Modal>
</template>

<style scoped>
.ssh-key { user-select: text; overflow-wrap: anywhere; }
</style>
