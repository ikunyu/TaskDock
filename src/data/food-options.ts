export interface FoodOption {
  name: string;
  place: string;
  price: FoodPrice;
}
export type FoodPrice = '低' | '中' | '高';

// Source: 吃什么.xlsx (店名 / 位置 / 价格). Regenerate with scripts/import-food.py.
export const FOOD_OPTIONS: FoodOption[] = [
  { name: "原汤牛肉粉", place: "广八路", price: "低" as FoodPrice },
  { name: "淮南牛肉粉", place: "广八路", price: "低" as FoodPrice },
  { name: "襄阳牛肉面", place: "广八路", price: "低" as FoodPrice },
  { name: "鸡公煲", place: "广八路", price: "低" as FoodPrice },
  { name: "黄焖鸡", place: "广八路", price: "低" as FoodPrice },
  { name: "一口番茄", place: "广八路", price: "低" as FoodPrice },
  { name: "陕西油泼面", place: "广八路", price: "低" as FoodPrice },
  { name: "牛肉粿条", place: "广八路", price: "低" as FoodPrice },
  { name: "广八路水饺", place: "广八路", price: "低" as FoodPrice },
  { name: "河南烩面", place: "广八路", price: "低" as FoodPrice },
  { name: "李师傅牛肉面", place: "广八路", price: "低" as FoodPrice },
  { name: "黄小渝干锅", place: "广八路", price: "低" as FoodPrice },
  { name: "毛哥长沙菜", place: "广八路", price: "中" as FoodPrice },
  { name: "财鱼面", place: "广八路", price: "低" as FoodPrice },
  { name: "夹一切火烧", place: "广八路", price: "低" as FoodPrice },
  { name: "广东肠粉", place: "广八路", price: "低" as FoodPrice },
  { name: "鸡蛋灌饼", place: "广八路", price: "低" as FoodPrice },
  { name: "烧饼", place: "广八路", price: "低" as FoodPrice },
  { name: "鱿鱼", place: "广八路", price: "中" as FoodPrice },
  { name: "赵记怪味面", place: "广八路", price: "低" as FoodPrice },
  { name: "嘴巴馄饨", place: "广八路", price: "低" as FoodPrice },
  { name: "螺蛳粉", place: "广八路", price: "低" as FoodPrice },
  { name: "二食堂卤肉饭", place: "校内", price: "低" as FoodPrice },
  { name: "三食堂楚香缘", place: "校内", price: "低" as FoodPrice },
  { name: "三食堂羊肉泡馍", place: "校内", price: "低" as FoodPrice },
  { name: "三食堂朝阳州", place: "校内", price: "低" as FoodPrice },
  { name: "武大家常菜", place: "校内", price: "中" as FoodPrice },
  { name: "三食堂麻辣香锅", place: "校内", price: "低" as FoodPrice },
  { name: "三食堂药膳鸡", place: "校内", price: "中" as FoodPrice },
  { name: "小北门面馆", place: "校内", price: "低" as FoodPrice },
  { name: "三米粥铺", place: "校内", price: "低" as FoodPrice },
  { name: "四食堂", place: "校内", price: "低" as FoodPrice },
  { name: "珞珈门面馆", place: "珞珈门", price: "低" as FoodPrice },
  { name: "东北菜", place: "珞珈门", price: "中" as FoodPrice },
  { name: "熊麻婆盖饭", place: "珞珈门", price: "低" as FoodPrice },
  { name: "大碗先生", place: "银泰/未来城/群光", price: "中" as FoodPrice },
  { name: "和府捞面", place: "银泰/未来城/群光", price: "中" as FoodPrice },
  { name: "叶翠翠米线", place: "银泰/未来城/群光", price: "中" as FoodPrice },
  { name: "泰熙家", place: "银泰/未来城/群光", price: "中" as FoodPrice },
  { name: "菜来来", place: "银泰/未来城/群光", price: "高" as FoodPrice },
  { name: "笨萝卜", place: "银泰/未来城/群光", price: "高" as FoodPrice },
  { name: "长白山韩料", place: "银泰/未来城/群光", price: "高" as FoodPrice },
  { name: "云南米线", place: "银泰/未来城/群光", price: "中" as FoodPrice },
  { name: "遇见小面", place: "银泰/未来城/群光", price: "中" as FoodPrice },
  { name: "喜家德水饺", place: "银泰/未来城/群光", price: "中" as FoodPrice },
];

export const FOOD_PLACES: string[] = [...new Set(FOOD_OPTIONS.map((item) => item.place))];
export const FOOD_PRICES: FoodPrice[] = ['低', '中', '高'];
