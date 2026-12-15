"""Generate registry data and the inventory model with built-in material sprites."""
import json
from pathlib import Path
root = Path(__file__).resolve().parents[1]
def save(path, data):
    dest = root / (path + ".json")
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
data = "data/baggage_horizon/"
assets = "assets/baggage_horizon/"
carrier = "baggage_horizon:carrier"
save(data+"horizon/item/carrier", {"template":"minecraft:paper","max_stack_size":1})
save(data+"horizon/entity_type/porter", {
    "template":"minecraft:cat",
    "attributes":{"minecraft:max_health":20.0,"minecraft:movement_speed":0.32},
    "sounds":dict.fromkeys(["ambient","hurt","death"],"none")})
save(data+"horizon/menu/cargo", {"slots":27,"data_slots":0})
save(data+"horizon/creative_tab/travel", {"title":"itemGroup.baggage_horizon.travel","icon":carrier,"items":[carrier]})
save(data+"recipe/carrier", {"type":"minecraft:crafting_shaped","category":"misc",
    "pattern":[" L ","ICI","S S"],"key":{"L":"minecraft:leather","I":"minecraft:iron_ingot","C":"minecraft:chest","S":"minecraft:stick"},"result":{"id":carrier}})
for lang, label, name, tab in [("ru_ru","Походный сундук","Сундук-спутник","Багаж"),("en_us","Travelling chest","Porter","Baggage")]:
    save(assets+"lang/"+lang, {"item.baggage_horizon.carrier":label,"entity.baggage_horizon.porter":name,"itemGroup.baggage_horizon.travel":tab})
save(assets+"items/carrier",{"model":{"type":"minecraft:model","model":"baggage_horizon:item/carrier"}})
parts=[]
def box(a,b,tex):
    assert all(x < y for x,y in zip(a,b))
    parts.append({"from":a,"to":b,"faces":{f:{"texture":"#"+tex} for f in ["down","up","north","south","west","east"]}})
box([1,4,3],[15,9,13],"wood")
box([1,9,3],[15,9.5,13],"boot")
box([1,9.5,3],[15,12.5,13],"lid")
box([7,8,2],[9,11,3],"gold")
for x in [2,12]:
    box([x,3.8,2.9],[x+2,12.7,13.1],"strap")
    for z in [4,7,10]:
        box([x,2,z],[x+2,4,z+2],"gold")
        box([x,1,z-0.5],[x+2,2,z+2],"boot")
for x in [0,15]:
    box([x,6,6],[x+1,7,10],"gold")
textures={"wood":"spruce_planks","lid":"oak_planks","gold":"gold_block","strap":"oxidized_copper","boot":"dark_oak_planks","particle":"oak_planks"}
save(assets+"models/item/carrier",{"parent":"minecraft:block/block","textures":{k:"minecraft:block/"+v for k,v in textures.items()},"elements":parts})
