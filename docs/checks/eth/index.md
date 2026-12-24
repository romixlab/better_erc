# Ethernet checks

The `ETH` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **SNLA079** · TI, *AN-1469 PHYTER Design & Layout Guide*, SNLA079D (rev. April 2013). Magnetics, Bob Smith termination, MII series termination, clock and strap requirements for the DP838xx family; section and table numbers below refer to it. [ti.com/lit/an/snla079e](https://www.ti.com/lit/an/snla079e/snla079e.pdf)
- **SNLA076** · TI, *AN-1405 DP83848 Single 10/100 Mb/s Ethernet Transceiver RMII Mode*, SNLA076A (rev. April 2013). RMII reference clock and the elasticity buffer. [ti.com/lit/an/snla076a](https://www.ti.com/lit/an/snla076a/snla076a.pdf)
- **DP83848C** · TI, *DP83848C/I/VYB/YB PHYTER* datasheet, SNLS266E. Current-mode 10/100 PHY: straps, PHY address, MDIO. [ti.com/lit/ds/symlink/dp83848c](https://www.ti.com/lit/ds/symlink/dp83848c.pdf)
- **DP83867** · TI, *DP83867IR/CR Robust, High Immunity 10/100/1000 Ethernet PHY* datasheet, SNLS484J (rev. June 2026). Voltage-mode gigabit PHY: 4-level straps, RGMII delay, reset timing. [ti.com/lit/ds/symlink/dp83867ir](https://www.ti.com/lit/ds/symlink/dp83867ir.pdf)
- **KSZ9031** · Microchip, *KSZ9031RNX Gigabit Ethernet Transceiver with RGMII Support* datasheet, DS00002117F. [ww1.microchip.com/…/00002117F.pdf](https://ww1.microchip.com/downloads/en/DeviceDoc/00002117F.pdf)
- **LAN8720A** · SMSC/Microchip, *LAN8720A/LAN8720Ai Small Footprint RMII 10/100 Ethernet Transceiver* datasheet, rev. 1.4 (Aug 2012). LED/strap sharing, REF_CLK modes, reset. [ww1.microchip.com/…/8720a.pdf](https://ww1.microchip.com/downloads/en/DeviceDoc/8720a.pdf)
- **TPS2378** · TI, *TPS2378 IEEE 802.3at PoE High-Power PD Interface* datasheet, SLVSB99C (rev. July 2015). [ti.com/lit/ds/symlink/tps2378](https://www.ti.com/lit/ds/symlink/tps2378.pdf)
- **RGMII 2.0** · Hewlett-Packard, *Reduced Gigabit Media Independent Interface (RGMII)*, version 2.0 (1 April 2002), archived copy. [web.archive.org/…/RGMIIv2_0_final_hp.pdf](https://web.archive.org/web/20160303171328/http://www.hp.com/rnd/pdfs/RGMIIv2_0_final_hp.pdf)
- **Linux ethernet-controller binding** · the devicetree schema whose comment block explains who adds the RGMII delay and how `phy-mode` says it. [kernel.org/…/ethernet-controller.yaml](https://www.kernel.org/doc/Documentation/devicetree/bindings/net/ethernet-controller.yaml)
- **IEEE 802.3** · *IEEE Standard for Ethernet*, by title: Clause 22 (MII and the MDIO management interface), Clause 33 (DTE power via MDI, i.e. PoE).
- **Wikipedia** · readable overviews: [Media-independent interface](https://en.wikipedia.org/wiki/Media-independent_interface) (MII, RMII, RGMII), [Medium-dependent interface](https://en.wikipedia.org/wiki/Medium-dependent_interface) (pinouts, Auto MDI-X), [Ethernet over twisted pair](https://en.wikipedia.org/wiki/Ethernet_over_twisted_pair), [Power over Ethernet](https://en.wikipedia.org/wiki/Power_over_Ethernet).
- **Ott** · Henry W. Ott, *Electromagnetic Compatibility Engineering* (Wiley, 2009), chapters 3 (grounding) and 12 (digital circuit radiation, common-mode cable radiation).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`ETH-1` Magnetics centre taps terminated for the wrong PHY type](eth-1.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ETH-2` RGMII delay missing or doubled](eth-2.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ETH-3` MDIO without a pull-up](eth-3.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`ETH-4` PHY address strap unset, duplicate or 0](eth-4.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`ETH-5` Ethernet pairs without a proper Bob Smith termination](eth-5.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ETH-6` RMII REF_CLK direction wrong](eth-6.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`ETH-7` PHY LED pulls its strap pin to the wrong level](eth-7.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`ETH-8` MDI pair polarity or order wrong at the jack](eth-8.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ETH-9` PHY crystal tolerance above ±50 ppm](eth-9.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`ETH-10` PoE device without isolation or a classification resistor](eth-10.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ETH-11` RGMII / RMII lines without series resistors](eth-11.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ETH-12` PHY reset released early, or without a pull](eth-12.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ETH-13` Ethernet magnetics not rated for the design](eth-13.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ETH-14` PHY multi-level strap divider computed wrong](eth-14.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |

<!-- berc:checks-end -->
