<script setup lang="ts">
import { computed } from "vue";
import { Button } from "@/components/ui/button";
import { useKnowledgeLinks } from "@/composables/useKnowledgeLinks";
import { useWorkbench } from "@/composables/useWorkbench";

const props = defineProps<{
  relPath: string;
  soId?: string;
}>();

const { activeView, inspectorState, navigateToRef } = useWorkbench();
const { getBacklinksForAsset } = useKnowledgeLinks();

const backlinks = computed(() => getBacklinksForAsset(props.relPath, props.soId));

function jumpWorkflow() {
  inspectorState.value.open = false;
  activeView.value = "workflow";
}
</script>

<template>
  <div
    v-if="backlinks.docs.length || backlinks.tasks.length"
    class="flex shrink-0 flex-wrap items-center gap-1.5 rounded-xl border border-border/50 bg-muted/25 px-2.5 py-1.5 text-[11px]"
  >
    <span class="text-muted-foreground">知识反链：</span>
    <Button
      v-for="bl in backlinks.docs"
      :key="bl.doc.id"
      variant="secondary"
      size="xs"
      class="h-5 px-2 text-[10px]"
      :title="bl.excerpt || bl.doc.rel_path"
      @click="navigateToRef('doc', bl.doc.rel_path)"
    >
      [[{{ bl.doc.title }}]]
    </Button>
    <Button
      v-for="tk in backlinks.tasks"
      :key="tk.id"
      variant="outline"
      size="xs"
      class="h-5 px-2 text-[10px]"
      @click="jumpWorkflow"
    >
      [{{ tk.done ? "已完成" : tk.status === "doing" ? "推进中" : tk.status === "review" ? "待联调" : "待办" }}] {{ tk.title }}
    </Button>
  </div>
</template>
