import io
import os

import discord
from discord import app_commands

from obfuscator import obfuscate

MAX_BYTES = 300_000  # batas ukuran file input

intents = discord.Intents.default()
client = discord.Client(intents=intents)
tree = app_commands.CommandTree(client)


@tree.command(name="obfuscate", description="Obfuscate script Lua Roblox")
@app_commands.describe(file="File script (.lua atau .txt)")
async def obfuscate_cmd(interaction: discord.Interaction, file: discord.Attachment):
    if file.size > MAX_BYTES:
        await interaction.response.send_message(
            f"File terlalu besar (maks {MAX_BYTES // 1000} KB).", ephemeral=True
        )
        return

    await interaction.response.defer(ephemeral=True)

    raw = await file.read()
    try:
        source = raw.decode("utf-8")
    except UnicodeDecodeError:
        await interaction.followup.send("File harus berupa teks UTF-8.", ephemeral=True)
        return

    result = obfuscate(source)
    name = os.path.splitext(file.filename)[0]
    out = discord.File(io.BytesIO(result.encode("utf-8")), filename=f"{name}_obf.lua")
    await interaction.followup.send("Selesai ✅", file=out, ephemeral=True)


@client.event
async def on_ready():
    await tree.sync()
    print(f"Login sebagai {client.user}")


client.run(os.environ["DISCORD_TOKEN"])
