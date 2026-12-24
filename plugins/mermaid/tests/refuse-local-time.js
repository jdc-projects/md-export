// Loaded before the plugin, to find any use of the computer's time zone.
for (const name of Object.getOwnPropertyNames(Date.prototype))
  if (/^[gs]et(?!UTC|Time$)|^to(?!ISOString|UTCString|JSON)/.test(name))
    Date.prototype[name] = () => {
      throw new Error(`local time: ${name}`);
    };
