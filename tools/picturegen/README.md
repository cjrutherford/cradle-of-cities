# Pictures of buildings

Paints the pictures that `tools/modelgen` turns into 3D models, using
[FLUX.2 klein 4B](https://huggingface.co/black-forest-labs/FLUX.2-klein-4B)
(Apache 2.0). `first-city.json` lists what the first game uses: what each
building looks like, and one style for all of them. A picture can be made `from`
an earlier one, so that a house stays the same house as it grows.

```sh
tools/picturegen/run.sh tools/picturegen/first-city.json pictures/            # all
tools/picturegen/run.sh tools/picturegen/first-city.json pictures/ granary    # one
```

It is installed on Shangri-La in `/mnt/toshiba/jank-triposg/pictures` by
`install.sh` and runs in a throwaway container without network, capped at 8 GB of
memory and 6 CPUs. Nothing stays running. It needs 4.5 GB of the graphics card, and
says so if something else is using it.
