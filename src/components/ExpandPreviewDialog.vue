<script setup lang="ts">
import { ref } from "vue";
import { CheckIcon, CopyIcon } from "@lucide/vue";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { useWorkbench } from "@/composables/useWorkbench";

const props = defineProps<{
  open: boolean;
  title: string;
  description?: string;
  copyText?: string;
  maxWidthClass?: string;
}>();

const emit = defineEmits<{
  (e: "update:open", val: boolean): void;
}>();

const { notify } = useWorkbench();
const copied = ref(false);

async function handleCopy() {
  if (!props.copyText) return;
  try {
    await navigator.clipboard.writeText(props.copyText);
    copied.value = true;
    notify("已复制到剪贴板");
    setTimeout(() => {
      copied.value = false;
    }, 1600);
  } catch (err) {
    notify(`复制失败: ${String(err)}`);
  }
}
</script>

<template>
  <Dialog :open="open" @update:open="emit('update:open', $event)">
    <DialogContent
      class="flex h-[82vh] max-w-4xl flex-col overflow-hidden"
      :class="maxWidthClass || 'sm:max-w-4xl'"
    >
      <DialogHeader class="shrink-0">
        <div class="flex items-start justify-between gap-3 pr-7">
          <div class="min-w-0">
            <DialogTitle class="truncate">{{ title }}</DialogTitle>
            <DialogDescription v-if="description" class="mt-1 truncate font-mono text-xs">
              {{ description }}
            </DialogDescription>
          </div>
          <Button
            v-if="copyText"
            variant="outline"
            size="xs"
            class="shrink-0 gap-1"
            @click="handleCopy"
          >
            <CheckIcon v-if="copied" class="size-3.5 text-emerald-500" />
            <CopyIcon v-else class="size-3.5" />
            <span>{{ copied ? "已复制" : "复制" }}</span>
          </Button>
        </div>
      </DialogHeader>

      <div class="min-h-0 flex-1 overflow-y-auto pr-1">
        <slot />
      </div>
    </DialogContent>
  </Dialog>
</template>
