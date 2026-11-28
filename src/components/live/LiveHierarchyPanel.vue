<script setup lang="ts">
import { computed, ref } from "vue";
import { CrosshairIcon, LayersIcon, RefreshCwIcon } from "@lucide/vue";
import type { LiveHierarchyNode } from "@/components/live/livePresets";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";

const props = defineProps<{
  hierarchy: LiveHierarchyNode[];
  isConnected: boolean;
  loading: boolean;
}>();

const emit = defineEmits<{
  (e: "refresh"): void;
  (e: "select-instance", instanceId: number, name: string): void;
}>();

const nodeSearch = ref("");

const flattenedHierarchy = computed(() => {
  const out: Array<{ node: LiveHierarchyNode; depth: number }> = [];
  const walk = (nodes: LiveHierarchyNode[], depth: number) => {
    for (const n of nodes) {
      out.push({ node: n, depth });
      if (Array.isArray(n.children) && n.children.length) walk(n.children, depth + 1);
    }
  };
  walk(props.hierarchy, 0);
  const q = nodeSearch.value.trim().toLowerCase();
  if (!q) return out.slice(0, 300);
  return out.filter((x) => (x.node.name || "").toLowerCase().includes(q)).slice(0, 220);
});
</script>

<template>
  <div class="flex min-h-0 flex-1 flex-col gap-2.5 overflow-hidden">
    <div class="flex shrink-0 items-center justify-between gap-2">
      <Input v-model="nodeSearch" placeholder="按名称筛选活场景内 GameObject..." class="h-8 max-w-xs text-xs" />
      <Button
        variant="outline"
        size="xs"
        class="gap-1.5"
        :disabled="!isConnected || loading"
        @click="emit('refresh')"
      >
        <RefreshCwIcon v-if="loading" class="size-3.5 animate-spin" />
        <LayersIcon v-else class="size-3.5" />
        <span>{{ loading ? "抓取中..." : "按需抓取场景树" }}</span>
      </Button>
    </div>

    <div class="min-h-0 flex-1 space-y-1 overflow-y-auto pr-1">
      <div
        v-for="(item, idx) in flattenedHierarchy"
        :key="`${item.node.instanceId || idx}`"
        class="flex items-center justify-between gap-2 rounded-lg border border-transparent px-2 py-1 text-xs hover:border-border/60 hover:bg-muted/45"
        :style="{ paddingLeft: `${item.depth * 14 + 8}px` }"
      >
        <div class="flex min-w-0 items-center gap-2">
          <span
            class="size-1.5 shrink-0 rounded-full"
            :class="item.node.activeInHierarchy === false || item.node.activeSelf === false ? 'bg-muted-foreground/40' : 'bg-emerald-500'"
          />
          <span class="truncate font-mono">{{ item.node.name || "(GameObject)" }}</span>
        </div>
        <Button
          v-if="item.node.instanceId"
          variant="ghost"
          size="xs"
          class="h-6 shrink-0 gap-1 px-2 text-[10px]"
          @click="emit('select-instance', item.node.instanceId, item.node.name || 'Object')"
        >
          <CrosshairIcon class="size-3" />
          <span>Unity 中选中</span>
        </Button>
      </div>

      <p v-if="!flattenedHierarchy.length" class="py-12 text-center text-xs text-muted-foreground">
        {{
          loading
            ? "正在从 Unity 编辑器按需读取场景树..."
            : isConnected
              ? "点击右上方「按需抓取场景树」加载当前打开场景物体层级（避免进页面卡顿）"
              : "连接 Unity 就绪后可按需抓取正在编辑的场景物体树"
        }}
      </p>
    </div>
  </div>
</template>
