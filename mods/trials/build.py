"""Port two specific Fabric source trees to Horizon 0.2. No Java execution."""
import json
import sys
from pathlib import Path
from zipfile import ZipFile, ZipInfo


def port(root, mod, name, item, translation):
    resources = Path(root) / 'src/main/resources'
    assets = resources / 'assets' / mod
    output = Path(__file__).with_name(mod + '.hmod')
    files = {'horizon-mod.toml': f'''id = "{mod}"
name = "{name}"
version = "0.1.0"
api = "0.2"
side = "both"
capabilities = ["registries"]
'''.encode()}

    def put(path, obj):
        files[path + '.json'] = json.dumps(obj, ensure_ascii=False, sort_keys=True).encode()

    # Replace Fabric item registration with a plain stackable item declaration.
    put(f'data/{mod}/horizon/item/{item}', {'template': 'minecraft:leather'})
    base = f'assets/{mod}'
    model = f'{mod}:item/{item}'
    put(f'{base}/items/{item}', {'model': {'type': 'minecraft:model', 'model': model}})
    put(f'{base}/models/item/{item}', {'parent': 'minecraft:item/generated', 'textures': {'layer0': model}})
    texture, = (assets / 'textures').glob(f'item*/{item}.png')
    files[f'{base}/textures/item/{item}.png'] = texture.read_bytes()
    for locale, label in [('en_us', name.split(' — ')[1]), ('vi_vn', translation)]:
        put(f'{base}/lang/{locale}', {f'item.{mod}.{item}': label})

    recipes = sorted((resources / 'data' / mod / 'recipes').glob('*.json'))
    assert len(recipes) == 3
    for path in recipes:
        recipe = json.loads(path.read_text())
        if 'key' in recipe:
            for key, value in recipe['key'].items():
                if isinstance(value, list):
                    value, = value
                recipe['key'][key] = value['item']
        else:
            recipe['ingredient'] = recipe['ingredient']['item']
        result = recipe['result']
        if isinstance(result, str):
            result = {'item': result}
        result['id'] = result.pop('item')
        recipe['result'] = result
        put(f'data/{mod}/recipe/{path.stem}', recipe)
    with ZipFile(output, 'w') as archive:
        for path, data in files.items():
            archive.writestr(ZipInfo(path), data)


if __name__ == '__main__':
    port(sys.argv[1], 'fleshyleather', 'Fleshy Leather — Rotten Leather', 'rotten_leather', 'Da thối')
    port(sys.argv[2], 'craftelytra', 'Craftable Elytra — Elytra Wing', 'elytra_wing', 'Cánh Elytra')
