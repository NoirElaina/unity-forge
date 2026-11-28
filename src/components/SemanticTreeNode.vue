<script setup lang="ts">
import { ref } from "vue";
import { ArrowUpRightIcon, BoxIcon, ChevronDownIcon, ChevronRightIcon, ComponentIcon, PackageIcon } from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import type { SemanticHierarchyNode } from "@/types/unity";

const props = withDefaults(
  defineProps<{
    node: SemanticHierarchyNode;
    depth?: number;
  }>(),
  { depth: 0 },
);

const emit = defineEmits<{
  (e: "jumpRef", payload: { kind: string; target: string }): void;
}>();

const expanded = ref(props.depth < 2);
</script>

<template>
  <div class="space-y-1.5">
    <div
      class="rounded-xl border border-border/60 bg-muted/25 p-2.5 text-xs transition-colors hover:border-border"
      :style="{ marginLeft: `${depth * 14}px` }"
    >
      <div class="flex items-center justify-between gap-2">
        <button
          type="button"
          class="flex min-w-0 flex-1 items-center gap-1.5 text-left"
          @click="expanded = !expanded"
        >
          <ChevronDownIcon v-if="expanded" class="size-3.5 shrink-0 text-muted-foreground" />
          <ChevronRightIcon v-else class="size-3.5 shrink-0 text-muted-foreground" />
          <PackageIcon v-if="node.node_kind === 'PrefabInstance'" class="size-3.5 shrink-0 text-indigo-500" />
          <BoxIcon v-else class="size-3.5 shrink-0 text-muted-foreground" />
          <span class="truncate font-semibold">{{ node.name }}</span>
          <Badge v-if="!node.active" variant="outline" class="h-4 px-1 text-[10px] text-muted-foreground">禁用</Badge>
          <Badge v-if="node.tag && node.tag !== 'Untagged'" variant="secondary" class="h-4 px-1 text-[10px]">
            {{ node.tag }}
          </Badge>
        </button>

        <div class="flex shrink-0 items-center gap-1.5">
          <Button
            v-if="node.prefab_source && !node.prefab_source.startsWith('GUID:')"
            variant="ghost"
            size="xs"
            class="h-5 gap-1 px-1.5 font-mono text-[10px]"
            @click="emit('jumpRef', { kind: 'asset', target: node.prefab_source })"
          >
            <span>{{ node.prefab_source.split("/").pop() }}</span>
            <ArrowUpRightIcon class="size-2.5" />
          </Button>
          <span class="font-mono text-[10px] text-muted-foreground">#{{ node.file_id }}</span>
        </div>
      </div>

      <div v-if="expanded && node.components.length" class="mt-2 space-y-1.5 pl-4">
        <div
          v-for="comp in node.components"
          :key="comp.file_id + comp.kind"
          class="rounded-lg border border-border/50 bg-background/80 px-2.5 py-2"
        >
          <div class="flex items-center justify-between gap-2">
            <div class="flex min-w-0 items-center gap-1.5">
              <ComponentIcon class="size-3 shrink-0 text-muted-foreground" />
              <span class="truncate font-medium">{{ comp.kind }}</span>
            </div>
            <Button
              v-if="comp.script_path"
              variant="ghost"
              size="xs"
              class="h-5 gap-1 px-1.5 font-mono text-[10px] text-muted-foreground"
              @click="emit('jumpRef', { kind: 'asset', target: comp.script_path })"
            >
              <span>{{ comp.script_path.split("/").pop() }}</span>
              <ArrowUpRightIcon class="size-2.5" />
            </Button>
          </div>

          <div v-if="comp.props.length" class="mt-1.5 space-y-1 border-t border-border/40 pt-1.5">
            <div v-for="p in comp.props" :key="p.key" class="flex items-start justify-between gap-3 text-[11px]">
              <span class="shrink-0 font-mono text-muted-foreground">{{ p.key }}</span>
              <Button
                v-if="p.resolved_ref"
                variant="link"
                size="xs"
                class="h-auto min-w-0 truncate p-0 font-mono text-[11px]"
                @click="emit('jumpRef', { kind: p.ref_kind || 'asset', target: p.resolved_ref })"
              >
                {{ p.value }}
              </Button>
              <span v-else class="min-w-0 truncate text-right font-mono">{{ p.value }}</span>
            </div>
          </div>
        </div>
      </div>
    </div>

    <div v-if="expanded && node.children.length" class="space-y-1.5">
      <SemanticTreeNode
        v-for="child in node.children"
        :key="child.file_id"
        :node="child"
        :depth="depth + 1"
        @jump-ref="emit('jumpRef', $event)"
      />
    </div>
  </div>
</template>
