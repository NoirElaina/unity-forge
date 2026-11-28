<script setup lang="ts">
import { ChevronDownIcon, ChevronRightIcon, FolderIcon, FolderOpenIcon } from "@lucide/vue";

export interface FolderNode {
  name: string;
  path: string;
  count: number;
  totalBytes: number;
  children: FolderNode[];
}

defineProps<{
  node: FolderNode;
  selectedPath: string;
  expandedPaths: Set<string>;
  depth: number;
}>();

const emit = defineEmits<{
  (e: "select", path: string): void;
  (e: "toggle", path: string): void;
}>();
</script>

<template>
  <div>
    <button
      type="button"
      class="flex w-full min-w-0 items-center justify-between gap-1.5 rounded-xl px-2 py-1.5 text-left text-xs transition-colors"
      :class="
        selectedPath === node.path
          ? 'bg-muted font-medium text-foreground'
          : 'text-muted-foreground hover:bg-muted/60 hover:text-foreground'
      "
      :style="{ paddingLeft: `${depth * 12 + 8}px` }"
      @click="emit('select', node.path)"
    >
      <span class="flex min-w-0 items-center gap-1.5">
        <span
          v-if="node.children.length"
          class="flex size-4 shrink-0 items-center justify-center rounded hover:bg-background/60"
          @click.stop="emit('toggle', node.path)"
        >
          <ChevronDownIcon v-if="expandedPaths.has(node.path)" class="size-3" />
          <ChevronRightIcon v-else class="size-3" />
        </span>
        <span v-else class="size-4 shrink-0" />

        <FolderOpenIcon v-if="selectedPath === node.path" class="size-3.5 shrink-0 text-primary" />
        <FolderIcon v-else class="size-3.5 shrink-0" />
        <span class="truncate">{{ node.name }}</span>
      </span>

      <span class="shrink-0 font-mono text-[10px] opacity-70">{{ node.count }}</span>
    </button>

    <div v-if="node.children.length && expandedPaths.has(node.path)">
      <FolderTreeNode
        v-for="child in node.children"
        :key="child.path"
        :node="child"
        :selected-path="selectedPath"
        :expanded-paths="expandedPaths"
        :depth="depth + 1"
        @select="emit('select', $event)"
        @toggle="emit('toggle', $event)"
      />
    </div>
  </div>
</template>
