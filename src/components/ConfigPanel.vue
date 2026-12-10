<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import {
  FolderOpenOutline,
  CloseOutline,
  SettingsOutline,
  LockClosedOutline,
  ImageOutline,
  FlashOutline,
} from "@vicons/ionicons5";
import TogglePill from "./TogglePill.vue";
import { normalizeSharePath, pathDedupKey } from "../composables/useConfig";
import type { ServerConfig } from "../types";

const { t } = useI18n();

const props = defineProps<{
  config: ServerConfig;
  hoveredFeature: string;
}>();

const emit = defineEmits<{
  "select-path": [];
  "select-history-path": [path: string];
  "remove-history-path": [path: string];
  "update:hovered-feature": [feature: string];
}>();

const showHistory = ref(false);
const pathInputRef = ref<{ $el?: HTMLElement } | null>(null);

watch(
  () => props.config.path_history.length,
  (len) => {
    if (len === 0) {
      showHistory.value = false;
    }
  }
);

function openHistory() {
  if (props.config.path_history.length > 0) {
    showHistory.value = true;
  }
}

function handleClickOutside(e: MouseEvent) {
  const inputEl = pathInputRef.value?.$el;
  if (inputEl && e.target instanceof Node && inputEl.contains(e.target)) {
    return;
  }
  showHistory.value = false;
}

function handleSelectPath() {
  showHistory.value = false;
  emit("select-path");
}

function handleSelectHistory(path: string) {
  showHistory.value = false;
  emit("select-history-path", path);
}

function handleRemoveHistory(path: string) {
  emit("remove-history-path", path);
  if (props.config.path_history.length === 0) {
    showHistory.value = false;
  }
}

function isCurrentPath(item: string): boolean {
  if (!props.config.path) return false;
  const currentNorm = normalizeSharePath(props.config.path);
  const itemNorm = normalizeSharePath(item);
  if (currentNorm && itemNorm) {
    return pathDedupKey(currentNorm) === pathDedupKey(itemNorm);
  }
  return props.config.path === item;
}

const interfaceOptions = computed(() => [
  { label: t('config.interfaceAll'), value: "::" },
  { label: t('config.interfaceLocal'), value: "127.0.0.1" },
]);

const colorSchemeOptions = computed(() => [
  { label: t('colorSchemes.squirrel'), value: "squirrel" },
  { label: t('colorSchemes.archlinux'), value: "archlinux" },
  { label: t('colorSchemes.ayuDark'), value: "ayu-dark" },
  { label: t('colorSchemes.zenburn'), value: "zenburn" },
  { label: t('colorSchemes.monokai'), value: "monokai" },
]);

const featureDescriptions = computed<Record<string, string>>(() => ({
  random_route: t('features.randomRoute'),
  webdav: t('features.webdav'),
  download: t('features.download'),
  readme: t('features.readme'),
  hidden: t('features.hidden'),
}));
</script>

<template>
  <aside class="config-panel">
    <div class="section-title"><n-icon size="16" style="margin-right: 6px;"><SettingsOutline /></n-icon> {{ t('config.basic') }}</div>

    <div class="form-row">
      <label class="form-label">{{ t('config.sharePath') }}</label>
      <div class="form-control path-row">
        <n-popover
          v-model:show="showHistory"
          trigger="manual"
          placement="bottom-start"
          :show-arrow="false"
          :width="268"
          style="padding: 4px;"
          @clickoutside="handleClickOutside"
        >
          <template #trigger>
            <n-input
              ref="pathInputRef"
              :value="config.path"
              :placeholder="t('config.sharePathPlaceholder')"
              readonly
              size="small"
              style="flex: 1; min-width: 0;"
              @click="openHistory"
              @focus="openHistory"
              @keydown.esc="showHistory = false"
              @keydown.tab="showHistory = false"
            />
          </template>
          <div class="path-history-list">
            <div
              v-for="item in config.path_history"
              :key="item"
              class="path-history-item"
              :class="{ active: isCurrentPath(item) }"
              @mousedown.prevent
              @click="handleSelectHistory(item)"
            >
              <span class="path-history-text" :title="item">{{ item }}</span>
              <n-button
                quaternary
                circle
                size="tiny"
                :title="t('config.removePathHistory')"
                @mousedown.prevent
                @click.stop="handleRemoveHistory(item)"
              >
                <template #icon>
                  <n-icon><CloseOutline /></n-icon>
                </template>
              </n-button>
            </div>
          </div>
        </n-popover>
        <n-button type="primary" size="small" @click="handleSelectPath">
          <template #icon>
            <n-icon><FolderOpenOutline /></n-icon>
          </template>
        </n-button>
      </div>
    </div>

    <div class="form-row">
      <label class="form-label">{{ t('config.port') }}</label>
      <div class="form-control">
        <n-input-number :value="config.port" :min="1024" :max="65535" size="small" style="width: 100%;" @update:value="config.port = $event ?? config.port" />
      </div>
    </div>

    <div class="form-row">
      <label class="form-label">{{ t('config.interface') }}</label>
      <div class="form-control">
        <n-select :value="config.interfaces" :options="interfaceOptions" size="small" @update:value="config.interfaces = $event" />
      </div>
    </div>

    <div class="section-title"><n-icon size="15" style="margin-right: 5px;"><LockClosedOutline /></n-icon> {{ t('config.security') }}</div>

    <div class="form-row">
      <label class="form-label">{{ t('config.username') }}</label>
      <div class="form-control">
        <n-input :value="config.auth_username" :placeholder="t('config.usernamePlaceholder')" size="small" @update:value="config.auth_username = $event" />
      </div>
    </div>

    <div class="form-row">
      <label class="form-label">{{ t('config.password') }}</label>
      <div class="form-control">
        <n-input
          :value="config.auth_password"
          type="password"
          show-password-on="click"
          :placeholder="t('config.passwordPlaceholder')"
          size="small"
          @update:value="config.auth_password = $event"
        />
      </div>
    </div>

    <div class="toggle-row">
      <TogglePill v-model="config.upload" :label="t('config.upload')" />
      <TogglePill v-if="config.upload" v-model="config.mkdir" :label="t('config.mkdir')" />
    </div>

    <div class="section-title"><n-icon size="14" style="margin-right: 4px;"><ImageOutline /></n-icon> {{ t('config.display') }}</div>

    <div class="form-row">
      <label class="form-label">{{ t('config.colorScheme') }}</label>
      <div class="form-control">
        <n-select :value="config.color_scheme" :options="colorSchemeOptions" :placeholder="t('config.colorSchemePlaceholder')" size="small" @update:value="config.color_scheme = $event" />
      </div>
    </div>

    <div class="form-row">
      <label class="form-label">{{ t('config.title') }}</label>
      <div class="form-control">
        <n-input :value="config.title" size="small" @update:value="config.title = $event" />
      </div>
    </div>

    <div class="section-title"><n-icon size="15" style="margin-right: 5px;"><FlashOutline /></n-icon> {{ t('config.advanced') }}</div>
    <div class="two-col">
      <TogglePill v-model="config.random_route" :label="t('config.randomRoute')" feature-key="random_route" @hover="emit('update:hovered-feature', $event)" />
      <TogglePill v-model="config.webdav" :label="t('config.webdav')" feature-key="webdav" @hover="emit('update:hovered-feature', $event)" />
      <TogglePill v-model="config.download" :label="t('config.download')" feature-key="download" @hover="emit('update:hovered-feature', $event)" />
      <TogglePill v-model="config.readme" :label="t('config.readme')" feature-key="readme" @hover="emit('update:hovered-feature', $event)" />
      <TogglePill v-model="config.hidden" :label="t('config.hidden')" feature-key="hidden" @hover="emit('update:hovered-feature', $event)" />
    </div>

    <div class="feature-hint">
      <span>{{ hoveredFeature ? featureDescriptions[hoveredFeature] || '' : '' }}</span>
    </div>
  </aside>
</template>

<style scoped>
.config-panel {
  width: 336px;
  min-width: 336px;
  background: var(--bg-card);
  padding: 10px 14px 34px;
  overflow-y: auto;
  border-right: 1px solid var(--border-color);
  position: relative;
  transition: all var(--transition-speed) ease;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

/* Section card wrapper */
.config-panel > .section-title {
  margin-top: 6px;
  margin-bottom: 3px;
}

.config-panel > .section-title:first-child {
  margin-top: 0;
}

.form-row {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 8px;
  padding: 0 2px;
}

.form-label {
  flex-shrink: 0;
  width: 90px;
  font-size: 13px;
  color: var(--text-main);
  font-weight: 500;
  text-align: right;
  letter-spacing: 0.02em;
  white-space: nowrap;
  padding-top: 0;
}

.form-control {
  flex: 1;
  min-width: 0;
}

.path-row {
  display: flex;
  gap: 6px;
}

/* Folder open button refinement */
.path-row :deep(.n-button) {
  border-radius: 8px;
  transition: all 0.2s ease;
}

.path-row :deep(.n-button:hover) {
  transform: translateY(-1px);
  box-shadow: var(--shadow-md);
}

.toggle-row {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
  margin: 4px 0 6px;
  padding-left: 98px;
}

.two-col {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin: 4px 0 6px;
  padding-left: 98px;
}

.section-title {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 11px;
  font-weight: 700;
  color: var(--primary-color);
  text-transform: uppercase;
  margin: 14px 0 6px;
  padding: 4px 10px;
  border-radius: 8px;
  background: var(--bg-section-title);
  letter-spacing: 0.05em;
  transition: all var(--transition-speed) ease;
}

.section-title :deep(.n-icon) {
  color: var(--primary-color);
  opacity: 0.85;
}

.feature-hint {
  position: absolute;
  bottom: 0;
  left: 0;
  right: 0;
  padding: 6px 12px;
  font-size: 10px;
  color: var(--text-muted);
  background: var(--bg-glass);
  backdrop-filter: blur(12px);
  -webkit-backdrop-filter: blur(12px);
  border-top: 1px solid var(--border-color);
  line-height: 1.5;
  z-index: 1;
  min-height: 20px;
  display: flex;
  align-items: center;
  gap: 6px;
  transition: all var(--transition-speed) ease;
}

/* Smooth hover effect on all form controls */
.form-control :deep(.n-input:hover),
.form-control :deep(.n-input-number:hover),
.form-control :deep(.n-select:hover) {
  transition: all 0.2s ease;
}

.path-history-list {
  display: flex;
  flex-direction: column;
  gap: 2px;
  max-height: 240px;
  overflow-y: auto;
}

.path-history-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  padding: 5px 8px;
  border-radius: 6px;
  cursor: pointer;
  color: var(--text-main);
  font-size: 12px;
  transition: background-color 0.15s ease, color 0.15s ease;
}

.path-history-item:hover {
  background: var(--bg-url-item-hover);
}

.path-history-item.active {
  background: var(--pill-active-bg);
  color: var(--primary-color);
  font-weight: 500;
}

.path-history-text {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
