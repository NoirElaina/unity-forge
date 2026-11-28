<script setup lang="ts">
import { onMounted, onUnmounted, ref, watch } from "vue";
import * as echarts from "echarts";
import type { EChartsOption } from "echarts";

const props = defineProps<{
  option: EChartsOption;
  dark?: boolean;
}>();

const emit = defineEmits<{
  (e: "chartClick", params: unknown): void;
}>();

const elRef = ref<HTMLElement | null>(null);
let instance: echarts.ECharts | null = null;
let ro: ResizeObserver | null = null;

function applyOption() {
  if (!instance) return;
  instance.setOption(props.option, true);
}

onMounted(() => {
  if (!elRef.value) return;
  instance = echarts.init(elRef.value);
  instance.on("click", (params) => emit("chartClick", params));
  applyOption();
  ro = new ResizeObserver(() => instance?.resize());
  ro.observe(elRef.value);
});

watch(
  () => [props.option, props.dark],
  () => applyOption(),
  { deep: true },
);

onUnmounted(() => {
  ro?.disconnect();
  instance?.dispose();
});
</script>

<template>
  <div ref="elRef" class="h-full w-full" />
</template>
