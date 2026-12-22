<script setup lang="ts">
import FoodWheel from '../components/FoodWheel.vue';
</script>
<template>
  <main class="food-window">
    <FoodWheel />
  </main>
</template>
<style scoped>
.food-window {
  display: flex;
  flex: 1;
  min-height: 0;
  padding: 18px 22px;
  overflow: auto;
}
</style>
