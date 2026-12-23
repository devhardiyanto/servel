<script setup lang="ts">
// Kartu Indexes dan Foreign keys (KD-S1). Baris menjadi isian saat diedit atau baru.
import { computed, ref, watch } from 'vue'
import type { DbKind, SchemaForeignKey, SchemaIndex, TableInfo } from '../api'
import { changeState, columnNames, toggleRemoved, type Draft } from '../schemaDraft'
import { foreignKeyActions, foreignKeyTarget, indexKind } from '../structureKeys'
import Icon from './Icon.vue'

const props = defineProps<{ indexes: Draft<SchemaIndex>[]; foreignKeys: Draft<SchemaForeignKey>[]; primary: string[]; kind?: DbKind; referencedBy: TableInfo['referencedBy'] }>()
const open = ref(new Set<number>())
const actions = computed(() => foreignKeyActions(props.kind))
const hasSchema = computed(() => props.kind === 'postgres' || props.kind === 'mssql')
const total = computed(() => `${props.foreignKeys.length} out, ${props.referencedBy.length} in`)
const input = (event: Event) => (event.target as HTMLInputElement).value
const status = (row: Draft<unknown>) => ({ added: 'new', changed: 'changed', deleted: 'removed', '': '' })[changeState(row)]

watch(() => [...props.indexes, ...props.foreignKeys], (rows, before) => {
  for (const row of rows) if (!row.before && !row.value.name && !before.includes(row)) open.value.add(row.key)
})
function toggle(key: number): void {
  if (!open.value.delete(key)) open.value.add(key)
}
const vFocus = { mounted: (el: HTMLElement) => { el.focus(); el.closest('form')?.scrollIntoView({ block: 'nearest' }) } }
</script>

<template>
  <div class="st-cards">
    <section class="st-card" aria-label="Indexes">
      <h3>Indexes<span class="kd-help">{{ indexes.length }}</span></h3>
      <template v-for="r in indexes" :key="r.key">
        <form v-if="open.has(r.key) && !r.deleted" class="st-edit" :class="changeState(r)" @submit.prevent="toggle(r.key)">
          <label>Name<input v-model="r.value.name" v-focus class="kd-input mono" aria-label="Index name" spellcheck="false"></label>
          <label>Columns<input :value="r.value.columns.join(', ')" class="kd-input mono" aria-label="Index columns, comma separated" placeholder="status, due_at" spellcheck="false" @input="r.value.columns = columnNames(input($event))"></label>
          <label class="ck"><input v-model="r.value.unique" type="checkbox" aria-label="Unique index"> Unique</label>
          <span class="end"><button type="button" class="kd-btn sm quiet" @click="toggleRemoved(indexes, r)">Remove</button><button type="submit" class="kd-btn sm">Done</button></span>
        </form>
        <div v-else class="st-key" :class="changeState(r)">
          <code>{{ r.value.name || 'unnamed' }}</code><span class="more">({{ r.value.columns.join(', ') }}){{ r.before || r.value.unique ? ` · ${indexKind(r.value, primary)}` : '' }}</span>
          <span v-if="status(r)" class="kd-tag" :class="{ ok: status(r) === 'new', warn: status(r) === 'changed', err: status(r) === 'removed' }">{{ status(r) }}</span>
          <span v-if="r.value.editable" class="acts">
            <button v-if="!r.deleted" type="button" class="kd-ib" :aria-label="`Edit ${r.value.name}`" title="Edit" @click="toggle(r.key)"><Icon name="edit" /></button>
            <button type="button" class="kd-ib" :aria-label="`${r.deleted ? 'Restore' : 'Remove'} ${r.value.name}`" :title="r.deleted ? 'Restore' : 'Remove'" @click="toggleRemoved(indexes, r)"><Icon :name="r.deleted ? 'refresh' : 'trash'" /></button>
          </span>
        </div>
      </template>
      <p v-if="!indexes.length" class="kd-help">No indexes.</p>
    </section>

    <section class="st-card" aria-label="Foreign keys">
      <h3>Foreign keys<span class="kd-help">{{ total }}</span></h3>
      <template v-for="r in foreignKeys" :key="r.key">
        <form v-if="open.has(r.key) && !r.deleted" class="st-edit" :class="changeState(r)" @submit.prevent="toggle(r.key)">
          <label>Name<input v-model="r.value.name" v-focus class="kd-input mono" aria-label="Foreign key name" spellcheck="false"></label>
          <label>Columns<input :value="r.value.columns.join(', ')" class="kd-input mono" aria-label="Foreign key columns, comma separated" placeholder="customer_id" spellcheck="false" @input="r.value.columns = columnNames(input($event))"></label>
          <label v-if="hasSchema">Target schema<input :value="r.value.targetSchema ?? ''" class="kd-input mono" aria-label="Referenced schema" :placeholder="kind === 'mssql' ? 'dbo' : 'public'" spellcheck="false" @input="r.value.targetSchema = input($event) || null"></label>
          <label>Target table<input v-model="r.value.targetTable" class="kd-input mono" aria-label="Referenced table" placeholder="customers" spellcheck="false"></label>
          <label>Target columns<input :value="r.value.targetColumns.join(', ')" class="kd-input mono" aria-label="Referenced columns, comma separated" placeholder="id" spellcheck="false" @input="r.value.targetColumns = columnNames(input($event))"></label>
          <label>On delete<select v-model="r.value.onDelete" class="kd-input" aria-label="On delete"><option v-for="rule in actions" :key="rule">{{ rule }}</option></select></label>
          <label>On update<select v-model="r.value.onUpdate" class="kd-input" aria-label="On update"><option v-for="rule in actions" :key="rule">{{ rule }}</option></select></label>
          <span class="end"><button type="button" class="kd-btn sm quiet" @click="toggleRemoved(foreignKeys, r)">Remove</button><button type="submit" class="kd-btn sm">Done</button></span>
        </form>
        <template v-else>
          <div class="st-key" :class="changeState(r)">
            <code>{{ r.value.name || 'unnamed' }}</code>
            <span v-if="status(r)" class="kd-tag" :class="{ ok: status(r) === 'new', warn: status(r) === 'changed', err: status(r) === 'removed' }">{{ status(r) }}</span>
            <span v-if="r.value.editable" class="acts">
              <button v-if="!r.deleted" type="button" class="kd-ib" :aria-label="`Edit ${r.value.name}`" title="Edit" @click="toggle(r.key)"><Icon name="edit" /></button>
              <button type="button" class="kd-ib" :aria-label="`${r.deleted ? 'Restore' : 'Remove'} ${r.value.name}`" :title="r.deleted ? 'Restore' : 'Remove'" @click="toggleRemoved(foreignKeys, r)"><Icon :name="r.deleted ? 'refresh' : 'trash'" /></button>
            </span>
          </div>
          <div class="st-key" :class="changeState(r)"><code>{{ foreignKeyTarget(r.value) }}</code><span class="more">ON DELETE {{ r.value.onDelete }}</span></div>
        </template>
      </template>
      <div v-for="ref in referencedBy" :key="ref.table + ref.columns" class="st-key"><span class="kd-help">Referenced by</span><code>{{ ref.table }}.{{ ref.columns.join(', ') }}</code><span class="more">ON DELETE {{ ref.onDelete }}</span></div>
      <p v-if="!foreignKeys.length && !referencedBy.length" class="kd-help">No foreign keys.</p>
    </section>
  </div>
</template>
